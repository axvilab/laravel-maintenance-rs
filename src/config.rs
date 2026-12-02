use laravel::config::Section;
use laravel::cookie::SameSite;
use laravel::time::ExactDuration;

/// The package's settings, read from the environment. An application changes them in
/// `with_config`:
///
/// ```no_run
/// # use laravel::Application;
/// use laravel_maintenance::MaintenanceConfig;
///
/// # let _ =
/// Application::configure().with_config(|config, _| {
///     config.section_mut::<MaintenanceConfig>().except = vec!["up".into(), "webhooks/*".into()];
/// })
/// # ;
/// ```
#[derive(Debug, Clone, Section)]
pub struct MaintenanceConfig {
    /// Cache the maintenance state and the IP whitelist, so a request doesn't query the database.
    #[env("MAINTENANCE_CACHE", default = true)]
    pub cache: bool,
    /// The cache store to use, or `None` for the default store. With several servers, pick a
    /// store they share, such as `database` or `redis`.
    #[env("MAINTENANCE_CACHE_STORE")]
    pub cache_store: Option<String>,
    /// How long the cached state lives. Changes made through this package forget it at once;
    /// the TTL only bounds how long another server's cache may lag.
    #[env("MAINTENANCE_CACHE_TTL", seconds, default = 60)]
    pub cache_ttl: ExactDuration,
    /// Paths that maintenance mode never blocks, such as health checks and webhooks. A `*` is a
    /// wildcard, as in `webhooks/*`. Leading and trailing slashes don't matter.
    #[env("MAINTENANCE_EXCEPT", separator = ",")]
    pub except: Vec<String>,
    /// Whether `GET /{bypass_prefix}/{token}` sets the bypass cookie.
    #[env("MAINTENANCE_BYPASS_ROUTE", default = true)]
    pub bypass_route: bool,
    /// The first segment of the bypass URL.
    #[env("MAINTENANCE_BYPASS_PREFIX", default = "maintenance")]
    pub bypass_prefix: String,
    /// The name of the bypass cookie.
    #[env("MAINTENANCE_COOKIE", default = "laravel_maintenance")]
    pub cookie_name: String,
    /// How long the bypass cookie lives.
    #[env("MAINTENANCE_COOKIE_LIFETIME", minutes, default = 720)]
    pub cookie_lifetime: ExactDuration,
    /// The `SameSite` attribute of the bypass cookie. Keep `lax`: with `strict` the browser
    /// withholds the cookie on every cross-site navigation, so a user coming back from an
    /// external identity provider reaches the callback URL without it and gets the 503 page.
    #[env("MAINTENANCE_COOKIE_SAME_SITE", default = SameSite::Lax)]
    pub cookie_same_site: SameSite,
    /// The request header that carries a bypass token, for APIs and headless clients.
    #[env("MAINTENANCE_HEADER", default = "X-Maintenance-Token")]
    pub header_name: String,
    /// The view of the 503 page. Override the package's page by placing a file at
    /// `resources/views/vendor/maintenance/503.html`, or name a view of your own here.
    #[env("MAINTENANCE_VIEW", default = "maintenance::503")]
    pub view: String,
}
