use super::{order, order_filtered, parse_query, rank};
use crate::connections::Connection;
use std::collections::HashSet;
use tern_ssh::HostEntry;

fn host(alias: &str, host_name: &str) -> HostEntry {
    HostEntry {
        alias: alias.into(),
        host_name: host_name.into(),
        port: 22,
        user: Some("deploy".into()),
        identity_files: Vec::new(),
        proxy_command: None,
        ..Default::default()
    }
}

fn hosts() -> Vec<HostEntry> {
    vec![
        host("grape", "203.0.113.40"),
        host("strong-b", "192.168.1.40"),
        host("grape-2", "203.0.113.41"),
        host("tino_charge", "10.0.0.7"),
    ]
}

#[test]
fn match_indices_pinpoint_matched_characters_in_order() {
    assert_eq!(super::match_indices("stb", "strong-b"), vec![0, 1, 7]);
    assert!(super::match_indices("", "strong-b").is_empty());
    assert!(super::match_indices("zzz", "strong-b").is_empty());
}

#[test]
fn parse_query_extracts_active_tag_and_group_filters() {
    let q = parse_query("@active #db g:prod eu-01");
    assert!(q.active_only);
    assert_eq!(q.tags, vec!["db"]);
    assert_eq!(q.group.as_deref(), Some("prod"));
    assert_eq!(q.text, "eu-01");
}

#[test]
fn order_filtered_combines_facets_and_floats_active_sessions() {
    let conns = vec![
        Connection {
            name: "eu-db-1".into(),
            host: "10.0.0.1".into(),
            port: 22,
            user: "deploy".into(),
            group: Some("Production".into()),
            tags: vec!["postgres".into(), "eu".into()],
            ..Connection::default()
        },
        Connection {
            name: "us-api-1".into(),
            host: "10.0.0.2".into(),
            port: 22,
            user: "deploy".into(),
            group: Some("Production".into()),
            tags: vec!["api".into()],
            ..Connection::default()
        },
        Connection {
            name: "stg-db-1".into(),
            host: "10.0.0.3".into(),
            port: 22,
            user: "deploy".into(),
            group: Some("Staging".into()),
            tags: vec!["postgres".into()],
            ..Connection::default()
        },
    ];
    let labels: Vec<String> = conns.iter().map(crate::sidebar::search_label).collect();
    let aliases: Vec<&str> = conns.iter().map(|c| c.name.as_str()).collect();
    let active: HashSet<&str> = ["us-api-1"].into_iter().collect();

    // Empty query puts active session first.
    assert_eq!(
        order_filtered("", &conns, &labels, &aliases, &[], &active),
        vec![1, 0, 2]
    );
    // @active isolates live sessions.
    assert_eq!(
        order_filtered("@active", &conns, &labels, &aliases, &[], &active),
        vec![1]
    );
    // #postgres g:prod narrows to Production postgres hosts.
    assert_eq!(
        order_filtered("#postgres g:prod", &conns, &labels, &aliases, &[], &active),
        vec![0]
    );
}

#[test]
fn empty_query_keeps_config_order() {
    assert_eq!(rank("", &hosts()), vec![0, 1, 2, 3]);
    assert_eq!(rank("  ", &hosts()), vec![0, 1, 2, 3]);
}

#[test]
fn fuzzy_query_finds_scattered_letters_and_drops_the_rest() {
    assert_eq!(rank("stb", &hosts()), vec![1]);
    assert_eq!(rank("tch", &hosts()), vec![3]);
}

#[test]
fn address_is_searchable() {
    assert_eq!(rank("113.41", &hosts()), vec![2]);
}

#[test]
fn better_match_ranks_first_regardless_of_config_order() {
    let hosts = vec![
        host("s-t-r-o-n-g", "10.0.0.1"),
        host("strong-b", "10.0.0.2"),
    ];
    assert_eq!(rank("strong", &hosts), vec![1, 0]);
}

#[test]
fn an_empty_query_lists_recents_first_then_the_rest_in_order() {
    let hosts = hosts();
    let labels: Vec<String> = hosts.iter().map(|h| h.alias.clone()).collect();
    let aliases: Vec<&str> = hosts.iter().map(|h| h.alias.as_str()).collect();
    let recent = ["tino_charge", "gone", "grape"];
    assert_eq!(order("", &labels, &aliases, &recent), vec![3, 0, 1, 2]);
    assert_eq!(order("", &labels, &aliases, &[]), vec![0, 1, 2, 3]);
    assert_eq!(order("stb", &labels, &aliases, &recent), vec![1]);
}
