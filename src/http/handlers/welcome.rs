use laravel::inertia::{self, Page, props};

pub async fn show() -> Page {
    inertia::render("Welcome", props! {})
}

pub async fn syarat() -> Page {
    inertia::render("Legal/Syarat", props! {})
}

pub async fn privasi() -> Page {
    inertia::render("Legal/Privasi", props! {})
}

pub async fn pengembalian() -> Page {
    inertia::render("Legal/Pengembalian", props! {})
}
