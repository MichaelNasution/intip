/// Launches the native Win32 transparent snip overlay and runs Windows Runtime OcrEngine.
pub fn run_smart_ocr_async<F: FnOnce(String) + Send + 'static>(callback: F) {
    crate::platform::ocr_snip::run_interactive_ocr_snip_async(callback);
}
