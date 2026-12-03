use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct Google {
    /// The Google Workspace whose people may play, such as `example.com`. Nobody may sign in
    /// with Google until this is set.
    #[env("GOOGLE_WORKSPACE_DOMAIN")]
    pub workspace_domain: Option<String>,
}
