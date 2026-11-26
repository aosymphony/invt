//! A libvirt domain's XML (`virsh dumpxml`), read: its name, uuid, vCPU,
//! memory, disks and the labels vvft writes into its `<metadata>`.

use std::collections::BTreeMap;

use quick_xml::events::Event;
use quick_xml::Reader;

use crate::model::Disk;

/// The namespace of vvft's labels in a domain's `<metadata>`.
pub const LABELS_NS: &str = "https://aomation.de/ns/vvft/1";
/// The labels' namespace of the family's earlier name (read, never written).
pub const OLD_LABELS_NS: &str = "https://aomation.de/ns/vmmg/1";

/// One element.
#[derive(Debug, Default, Clone)]
pub struct El {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<El>,
    pub text: String,
}

impl El {
    pub fn attr(&self, k: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.as_str())
    }
    pub fn child(&self, n: &str) -> Option<&El> {
        self.children.iter().find(|c| c.name == n)
    }
    pub fn all<'a>(&'a self, n: &'a str) -> impl Iterator<Item = &'a El> + 'a {
        self.children.iter().filter(move |c| c.name == n)
    }
}

fn local(q: &[u8]) -> String {
    let s = String::from_utf8_lossy(q);
    s.rsplit(':').next().unwrap_or("").to_string()
}

fn element(e: &quick_xml::events::BytesStart) -> El {
    let mut el = El {
        name: local(e.name().as_ref()),
        ..El::default()
    };
    for a in e.attributes().flatten() {
        let k = String::from_utf8_lossy(a.key.as_ref()).to_string();
        let v = a
            .unescape_value()
            .map(|v| v.to_string())
            .unwrap_or_else(|_| String::from_utf8_lossy(&a.value).to_string());
        el.attrs.push((k, v));
    }
    el
}

/// The document's root element.
pub fn parse(xml: &str) -> Result<El, String> {
    let mut r = Reader::from_str(xml);
    let mut stack: Vec<El> = Vec::new();
    let mut root: Option<El> = None;
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) => stack.push(element(&e)),
            Ok(Event::Empty(e)) => {
                let el = element(&e);
                match stack.last_mut() {
                    Some(p) => p.children.push(el),
                    None => root = Some(el),
                }
            }
            Ok(Event::Text(t)) => {
                if let Some(p) = stack.last_mut() {
                    p.text
                        .push_str(&t.unescape().map(|c| c.to_string()).unwrap_or_default());
                }
            }
            Ok(Event::End(_)) => {
                let el = stack.pop().ok_or("an end without a start")?;
                match stack.last_mut() {
                    Some(p) => p.children.push(el),
                    None => root = Some(el),
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(e) => return Err(format!("at {}: {e}", r.buffer_position())),
        }
    }
    root.ok_or_else(|| "no element".to_string())
}

/// What `list vms` keeps of a domain.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Domain {
    pub name: String,
    pub uuid: String,
    pub cpus: Option<u64>,
    pub memory_mib: Option<u64>,
    pub disks: Vec<Disk>,
    pub labels: BTreeMap<String, String>,
}

fn kib(el: Option<&El>) -> Option<u64> {
    let el = el?;
    let n: u64 = el.text.trim().parse().ok()?;
    let unit = el.attr("unit").unwrap_or("KiB").to_ascii_lowercase();
    Some(match unit.as_str() {
        "b" | "bytes" => n / 1024,
        "k" | "kib" => n,
        "kb" => n * 1000 / 1024,
        "m" | "mib" => n * 1024,
        "mb" => n * 1_000_000 / 1024,
        "g" | "gib" => n * 1024 * 1024,
        "gb" => n * 1_000_000_000 / 1024,
        "t" | "tib" => n * 1024 * 1024 * 1024,
        _ => n,
    })
}

/// vvft's labels in `<metadata>` (its namespace, else the earlier one).
pub fn labels_of(metadata: Option<&El>) -> BTreeMap<String, String> {
    let Some(m) = metadata else {
        return BTreeMap::new();
    };
    let read = |ns: &str| -> Option<BTreeMap<String, String>> {
        let mut out = None;
        for l in m.all("labels").filter(|l| {
            l.attrs
                .iter()
                .any(|(k, v)| k.starts_with("xmlns") && v == ns)
        }) {
            let o = out.get_or_insert_with(BTreeMap::new);
            for x in l.all("label") {
                if let Some(k) = x.attr("key").filter(|k| !k.is_empty()) {
                    o.insert(k.to_string(), x.attr("value").unwrap_or("").to_string());
                }
            }
        }
        out
    };
    read(LABELS_NS)
        .or_else(|| read(OLD_LABELS_NS))
        .unwrap_or_default()
}

/// A domain from its `dumpxml`.
pub fn domain(xml: &str) -> Result<Domain, String> {
    let d = parse(xml)?;
    if d.name != "domain" {
        return Err(format!("not a domain's XML (<{}>)", d.name));
    }
    let vcpu = d.child("vcpu");
    let max: Option<u64> = vcpu.and_then(|v| v.text.trim().parse().ok());
    let cpus = vcpu
        .and_then(|v| v.attr("current"))
        .and_then(|c| c.parse().ok())
        .or(max);
    let disks = d
        .child("devices")
        .map(|dv| {
            dv.all("disk")
                .map(|k| {
                    let src = k.child("source");
                    let pick = |a: &str| src.and_then(|s| s.attr(a)).map(str::to_string);
                    Disk {
                        target: k
                            .child("target")
                            .and_then(|t| t.attr("dev"))
                            .unwrap_or("")
                            .to_string(),
                        device: k.attr("device").unwrap_or("disk").to_string(),
                        source: pick("file")
                            .or_else(|| pick("dev"))
                            .or_else(|| pick("name"))
                            .or_else(|| match (pick("pool"), pick("volume")) {
                                (Some(p), Some(v)) => Some(format!("{p}/{v}")),
                                _ => None,
                            })
                            .unwrap_or_default(),
                        format: k
                            .child("driver")
                            .and_then(|x| x.attr("type"))
                            .unwrap_or("")
                            .to_string(),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(Domain {
        name: d
            .child("name")
            .map(|n| n.text.trim().to_string())
            .unwrap_or_default(),
        uuid: d
            .child("uuid")
            .map(|n| n.text.trim().to_string())
            .unwrap_or_default(),
        cpus,
        memory_mib: kib(d.child("memory")).map(|k| k / 1024),
        disks,
        labels: labels_of(d.child("metadata")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<domain type='kvm' id='3'>
  <name>web01</name>
  <uuid>8c4b0c5e-0000-4000-8000-000000000001</uuid>
  <metadata>
    <ao:labels xmlns:ao="https://aomation.de/ns/vvft/1"><ao:label key="class" value="service"/><ao:label key="lab" value="anna &amp; co"/></ao:labels>
  </metadata>
  <memory unit='KiB'>4194304</memory>
  <vcpu placement='static' current='2'>4</vcpu>
  <devices>
    <disk type='file' device='disk'><driver name='qemu' type='qcow2'/><source file='/var/lib/libvirt/images/web01.qcow2'/><target dev='vda' bus='virtio'/></disk>
    <disk type='network' device='disk'><driver name='qemu' type='raw'/><source protocol='rbd' name='aopool/web01-data'/><target dev='vdb' bus='virtio'/></disk>
    <disk type='file' device='cdrom'><target dev='sda' bus='sata'/></disk>
  </devices>
</domain>"#;

    // tests: list vms
    #[test]
    fn a_domain_reads_its_size_disks_and_labels() {
        let d = domain(XML).unwrap();
        assert_eq!(
            (d.name.as_str(), d.cpus, d.memory_mib),
            ("web01", Some(2), Some(4096))
        );
        assert_eq!(d.disks.len(), 3);
        assert_eq!(
            (
                d.disks[0].target.as_str(),
                d.disks[0].source.as_str(),
                d.disks[0].format.as_str()
            ),
            ("vda", "/var/lib/libvirt/images/web01.qcow2", "qcow2")
        );
        assert_eq!(d.disks[1].source, "aopool/web01-data");
        assert_eq!(
            (d.disks[2].device.as_str(), d.disks[2].source.as_str()),
            ("cdrom", "")
        );
        assert_eq!(d.labels.get("class").map(String::as_str), Some("service"));
        assert_eq!(d.labels.get("lab").map(String::as_str), Some("anna & co"));
    }

    // tests: collect node
    #[test]
    fn not_a_domain_is_refused() {
        assert!(domain("<network><name>x</name></network>")
            .unwrap_err()
            .contains("not a domain"));
        assert!(domain("<domain><name>x</domain>").is_err());
    }
}
