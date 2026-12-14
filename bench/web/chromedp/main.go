// Tester Army's web benchmark with chromedp, written the way a chromedp user writes it: the
// installed Chrome (headless, a 1280 x 800 window, as every tool here runs), driven straight over
// its DevTools protocol from one compiled Go binary (no Node, no WebDriver), each step an action
// run with chromedp.Run and waiting for its element.
//
//	chromedp-bench <flow>.yaml    scenarios.go's port of bench/web-flows/<flow>.yaml
//	chromedp-bench --version
package main

import (
	"context"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"runtime/debug"
	"strings"

	"github.com/chromedp/cdproto/emulation"
	"github.com/chromedp/chromedp"
)

// base is the benchmark app's address.
var base = envOr("PRESTO_BENCH_WEB_URL", "http://127.0.0.1:4280")

func envOr(name, fallback string) string {
	if v := os.Getenv(name); v != "" {
		return v
	}
	return fallback
}

// phone is a phone of bench/web/phones.json: what PRESTO_BENCH_EMULATE names.
type phone struct {
	Width     int64   `json:"width"`
	Height    int64   `json:"height"`
	Scale     float64 `json:"scale"`
	UserAgent string  `json:"userAgent"`
}

// emulated reads the phone a run emulates, if any.
func emulated() (*phone, error) {
	name := os.Getenv("PRESTO_BENCH_EMULATE")
	if name == "" {
		return nil, nil
	}
	exe, err := os.Executable()
	if err != nil {
		return nil, err
	}
	text, err := os.ReadFile(filepath.Join(filepath.Dir(exe), "..", "phones.json"))
	if err != nil {
		return nil, err
	}
	all := map[string]phone{}
	if err := json.Unmarshal(text, &all); err != nil {
		return nil, err
	}
	p, ok := all[name]
	if !ok {
		return nil, fmt.Errorf("no phone called %s in phones.json", name)
	}
	return &p, nil
}

func version() string {
	if info, ok := debug.ReadBuildInfo(); ok {
		for _, d := range info.Deps {
			if d.Path == "github.com/chromedp/chromedp" {
				return d.Version
			}
		}
	}
	return "unknown"
}

func main() {
	arg := ""
	if len(os.Args) > 1 {
		arg = os.Args[1]
	}
	if arg == "--version" {
		fmt.Println("chromedp", strings.TrimPrefix(version(), "v"))
		return
	}
	name := strings.TrimSuffix(strings.TrimSuffix(filepath.Base(arg), ".yaml"), ".yml")
	scenario, ok := scenarios[name]
	if !ok {
		fmt.Fprintf(os.Stderr, "no chromedp test of %s\n", name)
		os.Exit(2)
	}

	// Headless Chrome of a 1280 x 800 window; the one CI pins (PRESTO_CHROME), else the installed one.
	opts := append([]chromedp.ExecAllocatorOption{}, chromedp.DefaultExecAllocatorOptions[:]...)
	opts = append(opts, chromedp.WindowSize(1280, 800))
	if chrome := os.Getenv("PRESTO_CHROME"); chrome != "" {
		opts = append(opts, chromedp.ExecPath(chrome))
	}
	allocCtx, cancelAlloc := chromedp.NewExecAllocator(context.Background(), opts...)
	defer cancelAlloc()
	ctx, cancel := chromedp.NewContext(allocCtx)
	defer cancel()

	failed := false
	if err := run(ctx, scenario); err != nil {
		failed = true
		fmt.Fprintf(os.Stderr, "%s: FAILED\n%v\n", name, err)
		// Where it was: the page's address, title and opening text.
		url, e1 := chromedp.Run(ctx, chromedp.Location())
		title, e2 := chromedp.Run(ctx, chromedp.Title())
		body, e3 := chromedp.Run(ctx, chromedp.Evaluate[string](`document.body ? document.body.innerText.slice(0, 300) : "(no body)"`))
		if e1 == nil && e2 == nil && e3 == nil {
			fmt.Fprintf(os.Stderr, "at %s (%s): %q\n", url, title, body)
		} else {
			fmt.Fprintf(os.Stderr, "page not readable: %v %v %v\n", e1, e2, e3)
		}
	} else {
		fmt.Printf("%s: passed\n", name)
	}
	cancel()
	cancelAlloc()
	if failed {
		os.Exit(1)
	}
}

// run starts the browser, emulates the phone if one is asked for, and runs the scenario.
func run(ctx context.Context, scenario func(*flow)) (err error) {
	// A step that fails aborts the flow with a panic (see scenarios.go): its error is the flow's.
	defer func() {
		if r := recover(); r != nil {
			if e, ok := r.(error); ok {
				err = e
			} else {
				err = fmt.Errorf("%v", r)
			}
		}
	}()
	p, err := emulated()
	if err != nil {
		return err
	}
	if err := chromedp.Do(ctx); err != nil { // starts the browser
		return err
	}
	if p != nil {
		if err := chromedp.Do(ctx, chromedp.EmulateViewport(p.Width, p.Height, chromedp.EmulateScale(p.Scale), chromedp.EmulateMobile, chromedp.EmulateTouch)); err != nil {
			return err
		}
		if _, err := chromedp.Call(ctx, emulation.SetUserAgentOverride, emulation.SetUserAgentOverrideParams{UserAgent: p.UserAgent}); err != nil {
			return err
		}
	}
	scenario(&flow{ctx: ctx, phone: p != nil})
	return nil
}
