//! The setter macros expand and set the fields of a builder

/// Fields that a setter macro sets
#[derive(Debug, Default, PartialEq)]
struct Setters<const FLUENT: bool> {
    name: Option<String>,
    size: Option<u32>,
    tags: Option<Vec<String>>,
    labels: Option<std::collections::HashMap<String, String>>,
}

impl Setters<false> {
    openai_rust_sdk::impl_string_setters!(name);
    openai_rust_sdk::impl_option_setters!(size: u32);
    openai_rust_sdk::impl_vec_setters!(tags: String);
    openai_rust_sdk::impl_map_setters!(labels);
}

impl Setters<true> {
    openai_rust_sdk::impl_fluent_setters! {
        self;
        string: [name];
        option: [size: u32];
        vec: [tags: String];
        map: [labels];
    }
}

#[test]
fn setter_macros_expand() {
    let labels = std::collections::HashMap::from([("a".to_string(), "b".to_string())]);
    let plain = Setters::<false>::default()
        .name("n")
        .size(1)
        .tags("x".into())
        .tags("y".into())
        .labels(labels.clone());
    let fluent = Setters::<true>::default()
        .name("n")
        .size(1)
        .tags("x".into())
        .tags("y".into())
        .labels(labels.clone());
    let tags = Some(vec!["x".to_string(), "y".to_string()]);
    for (name, size, given, map) in [
        (plain.name, plain.size, plain.tags, plain.labels),
        (fluent.name, fluent.size, fluent.tags, fluent.labels),
    ] {
        assert_eq!(name.as_deref(), Some("n"));
        assert_eq!(size, Some(1));
        assert_eq!(given, tags);
        assert_eq!(map.as_ref(), Some(&labels));
    }
}
