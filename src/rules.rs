//! The shape of the generated type rules.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Requirement {
    Required,
    Optional,
    Prohibited,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ComponentRule {
    pub(crate) requirement: Requirement,
    pub(crate) lowercase: bool,
    pub(crate) permitted: Option<fn(&str) -> bool>,
}

#[derive(Debug)]
pub(crate) struct TypeRule {
    pub(crate) name: &'static str,
    pub(crate) namespace: ComponentRule,
    pub(crate) name_rule: ComponentRule,
    pub(crate) version: ComponentRule,
    pub(crate) subpath: ComponentRule,
    pub(crate) required_qualifiers: &'static [&'static str],
}

pub(crate) fn lookup(name: &str) -> Option<&'static TypeRule> {
    let types = crate::types::TYPES;
    types
        .binary_search_by(|rule| rule.name.cmp(name))
        .ok()
        .map(|index| &types[index])
}
