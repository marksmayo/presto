// Raw UiAutomator on the Android benchmark: Google's own UI-automation library, written as the
// instrumentation tests Android's documentation shows (androidx.test.uiautomator over UiDevice,
// By and UiObject2), one test per scenario. The empty app is only what the test APK instruments.
plugins {
    id("com.android.application")
}

android {
    namespace = "dev.presto.uia"
    compileSdk = 36
    defaultConfig {
        applicationId = "dev.presto.uia"
        minSdk = 26
        targetSdk = 36
        versionCode = 1
        versionName = "1"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }
    buildTypes {
        getByName("debug") { isMinifyEnabled = false }
    }
}

dependencies {
    androidTestImplementation("androidx.test.uiautomator:uiautomator:2.4.1")
    androidTestImplementation("androidx.test:runner:1.7.0")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
}
