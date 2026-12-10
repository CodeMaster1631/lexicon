use std::fs::File;
use std::io::Read;
use std::path::Path;

use flate2::read::MultiGzDecoder;
use roxmltree::{Document, Node, ParsingOptions};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::Result;

const MAX_COMPRESSED: u64 = 32 * 1024 * 1024;
const MAX_XML: u64 = 160 * 1024 * 1024;
const HEADER: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
    "<!DOCTYPE LexicalResource SYSTEM \"http://globalwordnet.github.io/schemas/WN-LMF-1.3.dtd\">\n",
);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SourceSpec {
    pub id: String,
    pub name: String,
    pub version: String,
    pub language: String,
    pub format: String,
    pub url: String,
    pub sha256: String,
    pub license: String,
    pub license_url: String,
    pub attribution: String,
}

#[derive(Deserialize)]
struct Manifest {
    oewn: SourceSpec,
}

pub(crate) fn source_spec() -> Result<SourceSpec> {
    let manifest: Manifest = toml::from_str(include_str!("../../../data/sources.toml"))?;
    Ok(manifest.oewn)
}

pub(crate) fn verified_xml(path: &Path, source: &SourceSpec) -> Result<String> {
    let archive = read_bounded(File::open(path)?, MAX_COMPRESSED, "gzip archive")?;
    let actual = format!("{:x}", Sha256::digest(&archive));
    if actual != source.sha256 {
        return Err(format!(
            "Archive SHA-256 mismatch: expected {}, got {actual}",
            source.sha256
        )
        .into());
    }
    let xml = read_bounded(
        MultiGzDecoder::new(archive.as_slice()),
        MAX_XML,
        "decompressed XML",
    )?;
    Ok(String::from_utf8(xml)?)
}

fn read_bounded(reader: impl Read, limit: u64, description: &str) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(format!("{description} exceeds the {limit}-byte limit").into());
    }
    Ok(bytes)
}

pub(crate) fn parse(xml: &str) -> Result<Document<'_>> {
    // Strip the exact published DTD declaration. The parser rejects every other DTD
    // and never resolves entities from the network or filesystem.
    let doc = Document::parse_with_options(
        xml.strip_prefix(HEADER).unwrap_or(xml),
        ParsingOptions {
            nodes_limit: 3_000_000,
            ..ParsingOptions::default()
        },
    )?;
    if !doc.root_element().has_tag_name("LexicalResource") {
        return Err("Expected a WN-LMF LexicalResource element".into());
    }
    Ok(doc)
}

pub(crate) fn lexicon<'a>(doc: &'a Document<'a>, source: &SourceSpec) -> Result<Node<'a, 'a>> {
    let root = doc.root_element();
    check_children(root, &["Lexicon"])?;
    let lexicon = only_child(root, "Lexicon")?;
    for (key, expected) in [
        ("id", &source.id),
        ("version", &source.version),
        ("language", &source.language),
        ("license", &source.license_url),
    ] {
        if attribute(lexicon, key)?.trim_end_matches('/') != expected.trim_end_matches('/') {
            return Err(format!("Lexicon {key} does not match the source manifest").into());
        }
    }
    check_children(lexicon, &["LexicalEntry", "Synset", "SyntacticBehaviour"])?;
    Ok(lexicon)
}

pub(crate) fn check_children(parent: Node<'_, '_>, allowed: &[&str]) -> Result<()> {
    for child in parent.children().filter(Node::is_element) {
        if child.tag_name().namespace().is_some() || !allowed.contains(&child.tag_name().name()) {
            return Err(format!(
                "Unexpected <{}> in <{}>",
                child.tag_name().name(),
                parent.tag_name().name()
            )
            .into());
        }
    }
    Ok(())
}

pub(crate) fn children<'a, 'i>(
    node: Node<'a, 'i>,
    tag: &'static str,
) -> impl Iterator<Item = Node<'a, 'i>> {
    node.children().filter(move |child| child.has_tag_name(tag))
}

pub(crate) fn only_child<'a, 'i>(parent: Node<'a, 'i>, tag: &'static str) -> Result<Node<'a, 'i>> {
    let mut matches = children(parent, tag);
    let child = matches.next().ok_or_else(|| format!("Missing <{tag}>"))?;
    if matches.next().is_some() {
        return Err(format!("Expected one <{tag}>").into());
    }
    Ok(child)
}

pub(crate) fn attribute<'a>(node: Node<'a, '_>, attribute: &str) -> Result<&'a str> {
    node.attribute(attribute)
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| {
            format!(
                "Missing or empty {attribute} on <{}>",
                node.tag_name().name()
            )
            .into()
        })
}

pub(crate) fn text(node: Node<'_, '_>) -> Result<String> {
    check_children(node, &[])?;
    let text: String = node
        .children()
        .filter(Node::is_text)
        .filter_map(|child| child.text())
        .collect();
    if text.trim().is_empty() {
        return Err(format!("Empty <{}>", node.tag_name().name()).into());
    }
    Ok(text)
}

pub(crate) fn part_of_speech<'a>(node: Node<'a, '_>) -> Result<&'a str> {
    let pos = attribute(node, "partOfSpeech")?;
    if !matches!(pos, "n" | "v" | "a" | "s" | "r" | "c" | "p" | "x" | "u") {
        return Err(format!("Unknown part of speech {pos}").into());
    }
    Ok(pos)
}
