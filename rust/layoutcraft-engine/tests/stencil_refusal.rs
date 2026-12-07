//! A stencil that cannot be opened is refused in plain words, not with the words of the ZIP reader; and the package check answers
//! for every kind of file. Nothing here needs a file of someone else.
use layoutcraft_engine::Engine;

fn basic_stencil() -> Vec<u8> {
    layoutcraft_vsdx::builtin::builtin_stencil().expect("built-in stencil")
}

#[test]
fn an_empty_stencil_file_opens_as_a_stencil_without_shapes() {
    // Visio opens a 0-byte stencil as an empty one, so it is no error (docs/53)
    let mut engine = Engine::new();
    let answer: serde_json::Value = serde_json::from_str(&engine.stencil_open(Vec::new()).expect("opens")).expect("json");
    assert_eq!(answer["masters"].as_array().map(Vec::len), Some(0));
    assert_eq!(answer["empty"], true);
    // it takes a place in the list, and the next stencil gets a later one
    let next: serde_json::Value = serde_json::from_str(&engine.stencil_open(basic_stencil()).expect("opens")).expect("json");
    assert!(next["index"].as_u64() > answer["index"].as_u64());
    // it has no shapes to show or drop
    assert!(engine.stencil_thumb(answer["index"].as_u64().unwrap_or(0) as usize, "1").is_err());
}

#[test]
fn a_damaged_stencil_says_it_is_damaged_and_text_says_it_is_not_a_stencil() {
    let whole = basic_stencil();
    let mut engine = Engine::new();
    let refusal = engine.stencil_open(whole[..whole.len() / 2].to_vec()).unwrap_err();
    assert!(refusal.contains("damaged"), "{refusal}");
    let refusal = engine.stencil_open(b"hello, this is text".to_vec()).unwrap_err();
    assert!(refusal.contains("not a stencil"), "{refusal}");
    // a refused file does not take a place in the list of open stencils
    let first = engine.stencil_open(basic_stencil()).expect("a healthy stencil opens");
    assert!(first.contains("\"index\":0"), "{first}");
}

#[test]
fn the_package_check_answers_for_a_stencil_and_for_an_empty_file() {
    let healthy: serde_json::Value = serde_json::from_str(&Engine::validate_package(&basic_stencil())).expect("json");
    assert_eq!(healthy["opens"], true);
    assert_eq!(healthy["errors"], 0, "{healthy}");

    let empty: serde_json::Value = serde_json::from_str(&Engine::validate_package(&[])).expect("json");
    assert_eq!(empty["opens"], false);
    assert!(empty["errors"].as_u64().unwrap_or(0) >= 1);
}
