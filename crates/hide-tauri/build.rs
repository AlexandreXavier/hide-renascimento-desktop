// tauri.conf.json and the capabilities, read while compiling. The interface must be built first,
// into ui/dist (npm run build in ui/), which the app embeds.
fn main() {
    tauri_build::build();
}
