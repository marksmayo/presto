import SwiftUI
import WebKit

// A web page with an input, in a WKWebView: the page writes "Focused: yes" when the input takes
// focus and "Value: ..." as it is typed into.
struct WebScreen: View {
    var body: some View {
        FocusPage().navigationTitle("Web")
    }
}

struct FocusPage: UIViewRepresentable {
    private static let html = """
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <body style="font: 20px -apple-system">
    <p><label for="c">Coupon code</label></p>
    <input id="c" style="font-size: 20px; width: 90%; height: 40px"
           onfocus="document.getElementById('f').textContent = 'Focused: yes'"
           oninput="document.getElementById('v').textContent = 'Value: ' + this.value">
    <p id="f">Focused: no</p>
    <p id="v">Value: none</p>
    </body>
    """

    func makeUIView(context: Context) -> WKWebView {
        let view = WKWebView()
        view.accessibilityIdentifier = "web-page"
        view.loadHTMLString(FocusPage.html, baseURL: nil)
        return view
    }

    func updateUIView(_ view: WKWebView, context: Context) {}
}
