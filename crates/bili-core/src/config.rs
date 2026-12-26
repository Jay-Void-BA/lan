#[derive(Clone, Copy, Debug)]
pub struct AppBrandConfig {
    pub display_name: &'static str,
    pub package_id: &'static str,
    pub version: &'static str,
    pub repo_url: &'static str,
    pub license: &'static str,
    pub upstream_ref: &'static str,
}

impl AppBrandConfig {
    pub fn current() -> Self {
        Self {
            display_name: "岚",
            package_id: "io.github.lan.mobile",
            version: env!("CARGO_PKG_VERSION"),
            repo_url: option_env!("LAN_REPO_URL").unwrap_or("https://github.com/Jay-Void-BA/lan"),
            license: "GNU GPL v3.0",
            upstream_ref: "https://github.com/jay3-yy/BiliPai",
        }
    }
}
