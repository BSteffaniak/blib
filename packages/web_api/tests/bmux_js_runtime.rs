//! The `JsRuntime` contract on `blib_js`.

#![cfg(feature = "blib_js")]

mod contract;

contract_tests!(blib_web_api::blib_js::BmuxJsEngine);
