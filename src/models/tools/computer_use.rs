//! Settings of the retired computer use preview tool

use crate::models::shapes::string_enum;
use crate::models::wire::tool_config;

string_enum! {
    /// The kind of computer that the preview tool controls
    pub enum ComputerEnvironment {
        /// Windows
        Windows = "windows",
        /// macOS
        Mac = "mac",
        /// Linux
        Linux = "linux",
        /// Ubuntu
        Ubuntu = "ubuntu",
        /// A web browser
        Browser = "browser",
    }
}

tool_config! {
    /// The `computer_use_preview` tool. Current models use
    /// [`EnhancedTool::Computer`](super::EnhancedTool::Computer), which takes no settings.
    ComputerUsePreviewConfig {
        required {
            /// The kind of computer
            environment: ComputerEnvironment,
            /// Width of the display in pixels
            display_width: u32,
            /// Height of the display in pixels
            display_height: u32,
        }
    }
}
