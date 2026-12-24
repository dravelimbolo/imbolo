//! Contrats acceptés et refusés.

#![allow(clippy::unwrap_used)]

use std::fs;

use imbolo_codegen::{CodegenError, Contract};

fn load(source: &str) -> Result<Contract, CodegenError> {
    let project = tempfile::tempdir().unwrap();
    let directory = project.path().join("contracts/m/src");
    fs::create_dir_all(&directory).unwrap();
    fs::write(directory.join("lib.rs"), source).unwrap();
    Contract::load(project.path(), "m")
}

#[test]
fn lit_les_operations() {
    let contract = load(
        "trait Prive {} pub trait M: Send { async fn f(&self, a: u64, b: Vec<String>) -> Result<Option<X>>; async fn g(&self) -> imbolo_runtime::Result<()>; }",
    )
    .unwrap();
    assert_eq!(contract.name, "M");
    assert_eq!(
        contract.operations[0].parameters[1],
        ("b".into(), "Vec < String >".into())
    );
    assert_eq!(contract.operations[0].output, "Option < X >");
    assert_eq!(contract.operations[1].output, "()");
}

#[test]
fn refuse_ce_qui_ne_se_transporte_pas() {
    for operation in [
        "fn f(&self) -> Result<()>;",
        "async fn f() -> Result<()>;",
        "async fn f(&mut self) -> Result<()>;",
        "async fn f(&self, a: &str) -> Result<()>;",
        "async fn f(&self, a: Box<dyn X>) -> Result<()>;",
        "async fn f<T>(&self, a: T) -> Result<()>;",
        "async fn f(&self) -> u64;",
        "async fn f(&self) -> Result<u64, X>;",
        "const N: u8;",
    ] {
        let result = load(&format!("pub trait M {{ {operation} }}"));
        assert!(
            matches!(result, Err(CodegenError::Unsupported { .. })),
            "{operation}"
        );
    }
    assert!(load("").is_err());
    assert!(load("pub trait A {} pub trait B {}").is_err());
    assert!(load("pub trait M<T> {}").is_err());
}
