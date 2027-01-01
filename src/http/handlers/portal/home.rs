use laravel::http::{Response, header};
use laravel::prelude::*;

use super::{escape_html, resolve_event};

pub async fn show(Params(subdomain): Params<String>) -> laravel::Result<Response> {
    let event = resolve_event(&subdomain).await?;
    let title = escape_html(&event.judul);
    let subdomain = escape_html(&event.subdomain);

    let html = format!(
        r#"<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<meta property="og:title" content="{title}">
<meta property="og:type" content="website">
</head>
<body>
<main>
<h1>{title}</h1>
<p>Portal pendaftaran resmi: {subdomain}</p>
</main>
</body>
</html>"#
    );

    Ok(Response::new(html).with_header(header::CONTENT_TYPE, "text/html; charset=utf-8"))
}
