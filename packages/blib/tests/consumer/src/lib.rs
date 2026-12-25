//! Every macro here must work for a crate that lists only `blib`.
#![cfg(test)]

use std::time::Duration;

use blib::ui_template::{Containers, container};

#[derive(Debug, blib::error_derive::Error)]
enum Error {
    #[error("no {0}")]
    Missing(String),
}

#[derive(Debug, PartialEq, blib::codec_derive::FlattenedVariants)]
enum Shape {
    Circle(u32),
    Square { side: u32 },
}

#[derive(Debug, PartialEq, blib::codec_derive::FlattenedEnum)]
enum Message {
    #[flattened]
    Shape(Shape),
}

#[derive(Default, blib::config_doc_derive::ConfigDoc)]
#[config_doc(section = "server")]
struct Server {
    /// The port to listen on.
    pub port: u16,
}

#[derive(Default, blib::docs_config_derive::ConfigDoc)]
#[config_doc(section = "client")]
struct Client {
    /// The host to connect to.
    pub host: String,
}

#[test]
fn derives_errors() {
    assert_eq!(Error::Missing("file".into()).to_string(), "no file");
}

#[test]
fn derives_flattened_enums() {
    for message in [Message::Shape(Shape::Circle(1)), Message::Shape(Shape::Square { side: 2 })] {
        let bytes = blib::codec::to_vec(&message).unwrap();
        assert_eq!(blib::codec::from_bytes::<Message>(&bytes).unwrap(), message);
    }
}

#[test]
fn derives_config_docs() {
    let server = <Server as blib::config_doc::ConfigDocSchema>::field_docs();
    let client = <Client as blib::docs_config::ConfigDocSchema>::field_docs();
    assert_eq!((server.len(), client.len()), (1, 1));
    assert_eq!((Server::default().port, Client::default().host), (0, String::new()));
}

#[test]
fn expands_templates() {
    let view: Containers = container! {
        div { button fx-click=fx { hide("menu") } { "Close" } }
    };
    assert_eq!(view.len(), 1);
}

#[blib::unsync::test]
async fn selects() {
    let first = blib::unsync::select! {
        () = blib::unsync::time::sleep(Duration::from_millis(1)) => "sleep",
        () = std::future::pending() => "never",
    };
    assert_eq!(first, "sleep");
}
