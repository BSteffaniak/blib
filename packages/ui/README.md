# HyperChad

A template-based UI framework for building cross-platform applications with a unified codebase. HyperChad enables developers to write UI templates once and deploy across desktop (Egui, FLTK), web (HTML, Vanilla JS), and server-side (Actix, Lambda) environments.

## Features

- **Multi-Renderer Architecture**: Support for Egui, FLTK, HTML, Vanilla JS, and server-side rendering
- **Template-Based UI**: Build interfaces using the `container!` macro system
- **Routing System**: Async router with navigation support
- **Action System**: Event handling and data flow management
- **State Persistence**: Key-value state store with optional SQLite persistence
- **Color Management**: Consistent theming across all renderers
- **JavaScript Bundling**: Automatic bundling for web deployments
- **Responsive Design**: Responsive triggers for adaptive layouts
- **Cross-Platform**: Desktop, web, and server applications from single codebase

## Installation

Add this to your `Cargo.toml`:

```toml
[dependencies]
hyperchad = "0.1.0"
```

## Usage

### Basic Application

```rust
use blib_ui::app::{App, AppBuilder};
use blib_ui::router::{Router, RoutePath, RouteRequest};
use blib_ui::template::container;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let router = Router::new()
        .with_route("/", |_req: RouteRequest| async move {
            container! {
                div {
                    h1 { "Welcome to HyperChad" }
                    button { "Click Me" }
                }
            }
        });

    let app = AppBuilder::new()
        .with_title("My App".to_string())
        .with_router(router)
        .build_default()?;

    app.run()?;
    Ok(())
}
```

### Template System

HyperChad uses a template macro system for building UIs:

```rust
use blib_ui::template::container;

let ui = container! {
    div id="user-card" class="card" {
        h2 { "User Profile" }
        p { "Email: user@example.com" }
        button fx-click=fx { navigate("/profile") } {
            "View Profile"
        }
    }
};
```

### Routing

```rust
use blib_ui::router::{Router, RoutePath, RouteRequest};

let router = Router::new()
    .with_route("/", |_req| async move {
        container! {
            div { "Home Page" }
        }
    })
    .with_route("/about", |_req| async move {
        container! {
            div { "About Page" }
        }
    })
    .with_route(RoutePath::LiteralPrefix("/user/".to_string()), |req| async move {
        let user_id = req.path.strip_prefix("/user/").unwrap_or("");
        container! {
            div {
                h1 { "User Profile" }
                p { format!("User ID: {}", user_id) }
            }
        }
    });
```

### State Management

HyperChad provides a simple key-value state store:

```rust
use blib_ui::state::{StateStore, sqlite::SqlitePersistence};
use serde_json::json;

let state = StateStore::new(SqlitePersistence::new_in_memory().await?);

// Set values
state.set("user_id", &json!("12345")).await?;
state.set("theme", &json!("dark")).await?;

// Get values
if let Some(user_id) = state.get::<serde_json::Value>("user_id").await? {
    println!("User ID: {}", user_id);
}

// With SQLite file persistence (requires "state-sqlite" feature)
#[cfg(feature = "state-sqlite")]
{
    use blib_ui::state::sqlite::SqlitePersistence;
    let state = StateStore::new(SqlitePersistence::new("app.db").await?);
}
```

### Action System

```rust
// Define actions in templates using the fx DSL
let ui = container! {
    div {
        button fx-click=fx { show("modal") } {
            "Open Modal"
        }
        button fx-click=fx { navigate("/success") } {
            "Submit"
        }
    }
};

// Actions support conditionals and logic (with "actions-logic" feature)
#[cfg(feature = "actions-logic")]
let ui = container! {
    button fx-click=fx {
        if get_visibility("panel") == visible() {
            hide("panel")
        } else {
            show("panel")
        }
    } {
        "Toggle Panel"
    }
};
```

## Programming Interface

### Core Types

```rust
// Container - the fundamental building block
pub struct Container {
    pub element: Element,
    pub children: Vec<Container>,
    // ... styling and layout fields
}

// Element - defines HTML/UI element types
pub enum Element {
    Div,
    Span,
    Button { r#type: Option<String> },
    Input { input: Input, name: Option<String>, autofocus: Option<bool> },
    Heading { size: HeaderSize },
    Image { source: Option<String>, alt: Option<String>, /* ... */ },
    Anchor { target: Option<LinkTarget>, href: Option<String> },
    // ... other variants
}
```

### Renderer Trait

```rust
use async_trait::async_trait;

#[async_trait]
pub trait Renderer: ToRenderRunner + Send + Sync {
    async fn init(&mut self, width: f32, height: f32, /* ... */)
        -> Result<(), Box<dyn std::error::Error>>;

    async fn render(&self, view: View) -> Result<(), Box<dyn std::error::Error>>;

    async fn emit_event(&self, event_name: String, event_value: Option<String>)
        -> Result<(), Box<dyn std::error::Error>>;

    fn add_responsive_trigger(&mut self, name: String, trigger: ResponsiveTrigger);

    fn set_element_defaults(&mut self, defaults: ElementDefaults);
}
```

### Application Builder

```rust
pub struct AppBuilder {
    // ...
}

impl AppBuilder {
    pub fn new() -> Self;
    pub fn with_title(self, title: String) -> Self;
    pub fn with_router(self, router: Router) -> Self;
    pub fn build<R: Renderer + /* ... */ + 'static>(self, renderer: R) -> Result<App<R>, BuilderError>;
}

pub struct App<R: Renderer + /* ... */> {
    pub renderer: R,
    pub router: Router,
    // ...
}

impl<R: Renderer + /* ... */> App<R> {
    pub fn run(self) -> Result<(), Error>;
    pub async fn serve(&mut self) -> Result<Box<dyn RenderRunner>, Error>;
    pub async fn generate(&self, output: Option<String>) -> Result<(), Error>;
    pub async fn clean(&self, output: Option<String>) -> Result<(), Error>;
}
```

## Configuration

### Feature Flags

```toml
[features]
default = ["all", "std"]

# Builds against the standard library. Without it, `actions`, `color`,
# `template`, `transformer` and `transformer-models` are `no_std` and only
# need `alloc`, and so is this crate when only those are enabled.
std = [
    "blib_ui_actions?/std",
    "blib_ui_color?/std",
    "blib_ui_template?/std",
    "blib_ui_transformer?/std",
    "blib_ui_transformer_models?/std",
]

# Renderer features
renderer-egui = ["blib_ui_egui"]
renderer-fltk = ["blib_ui_fltk"]
renderer-html = ["blib_ui_html"]
renderer-vanilla-js = ["blib_ui_vanilla_js"]

# Platform features
renderer-html-actix = ["blib_ui_html_actix"]
renderer-html-lambda = ["blib_ui_html_lambda"]
renderer-html-web-server = ["blib_ui_html_web_server"]

# State features
state = ["blib_ui_state"]
state-sqlite = ["blib_ui_state/persistence-sqlite"]

# Development features
actions-logic = ["blib_ui_actions/logic"]
debug = ["blib_ui_app/debug", "renderer-fltk-debug"]
```

## Renderer-Specific Usage

HyperChad supports multiple renderers through the `AppBuilder`. Use `build_default()` to automatically select the appropriate renderer based on enabled features, or use renderer-specific build methods:

```rust
use blib_ui::app::AppBuilder;

// Build with default renderer (based on features)
let app = AppBuilder::new()
    .with_title("My App".to_string())
    .with_router(router)
    .build_default()?;

// Or use renderer-specific methods when available:
// - build_egui(renderer) for Egui desktop apps
// - build_fltk(renderer) for FLTK desktop apps
// - build_html(renderer) for HTML rendering
// See the renderer module documentation for specific usage
```

### App Runtime Commands

`App::run()` dispatches to subcommands. Use one of these when running your binary:

```bash
# Start serving the application
your-app serve

# Generate static output (optional custom directory)
your-app gen --output ./gen

# Clean generated output (optional custom directory)
your-app clean --output ./gen

# Print dynamic routes
your-app dynamic-routes
```

## Testing

```bash
# Run all tests
cargo test

# Test specific renderer
cargo test --features "renderer-egui"

# Test with all renderers
cargo test --features "all"
```

## Error Handling

Each module provides its own error types:

```rust
use blib_ui::app::{Error as AppError, BuilderError};
use blib_ui::state::Error as StateError;
use blib_ui::router::ParseError;

// App errors
match app.run() {
    Ok(()) => println!("App completed successfully"),
    Err(AppError::IO(e)) => eprintln!("IO error: {}", e),
    Err(AppError::Builder(e)) => eprintln!("Builder error: {}", e),
    Err(e) => eprintln!("Error: {}", e),
}

// State errors
match state.get::<serde_json::Value>("key").await {
    Ok(Some(value)) => println!("Value: {}", value),
    Ok(None) => println!("Key not found"),
    Err(StateError::Serde(e)) => eprintln!("Serialization error: {}", e),
    Err(e) => eprintln!("Error: {}", e),
}
```

## Architecture

HyperChad is built on these core concepts:

1. **Templates**: Use the `container!` macro to define UI structure
2. **Containers**: Styled elements that form the UI tree
3. **Renderers**: Transform containers into platform-specific output
4. **Router**: Maps paths to content generators (async closures)
5. **Actions**: Handle events and trigger state changes or navigation
6. **State**: Optional key-value persistence layer

## See Also

- [`blib_ui_app`] - Application builder and runtime
- [`blib_ui_renderer`] - Base renderer trait
- [`blib_ui_egui`] - Egui desktop renderer implementation
- [`blib_ui_fltk`] - FLTK desktop renderer implementation
- [`blib_ui_html`] - HTML server-side renderer
- [`blib_ui_vanilla_js`] - Client-side JavaScript renderer
- [`blib_ui_state`] - State persistence system
- [`blib_ui_router`] - Routing functionality
- [`blib_ui_template`] - Template macro system
- [`blib_ui_actions`] - Action system for events
- [`blib_ui_color`] - Color management
- [`blib_ui_transformer`] - Container and element types

[`blib_ui_app`]: app
[`blib_ui_renderer`]: renderer
[`blib_ui_egui`]: renderer/egui
[`blib_ui_fltk`]: renderer/fltk
[`blib_ui_html`]: renderer/html
[`blib_ui_vanilla_js`]: renderer/vanilla_js
[`blib_ui_state`]: state
[`blib_ui_router`]: router
[`blib_ui_template`]: template
[`blib_ui_actions`]: actions
[`blib_ui_color`]: color
[`blib_ui_transformer`]: transformer
