//! This module owns the numeric projection of the external campaign log.

use super::{Error, refuse};
use serde_json::{Value, json};

fn transport(text: &str) -> Result<String, Error> {
    let report = text
        .replace("/tmp/keep-fs-", "@scratch-")
        .replace("/dev/loop", "@loop-");
    if !report.ends_with('\n')
        || report.len() > 4096
        || !report
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" \n.=_-,:@/".contains(&b))
    {
        return Err(refuse("unexpected launcher syntax"));
    }
    for word in report.split_ascii_whitespace() {
        if let Some(value) = word.strip_prefix("source=@loop-") {
            if value.parse::<u32>().is_err() {
                return Err(refuse("unexpected loop device"));
            }
        } else if let Some((prefix, tail)) = word.split_once("@scratch-") {
            let suffix = match prefix {
                "mount-point=" => "/m",
                "image=" => "/image",
                "" => "",
                _ => return Err(refuse("unexpected launcher field")),
            };
            let id = tail.strip_suffix(suffix).and_then(|id| id.split_once('-'));
            if !id.is_some_and(|(pid, n)| pid.parse::<u32>().is_ok() && n.parse::<u16>().is_ok()) {
                return Err(refuse("unexpected scratch path"));
            }
        } else if word.contains(['@', '/']) {
            return Err(refuse("unexpected launcher path"));
        }
    }
    Ok(report)
}

pub(super) fn observe(bytes: &[u8], mount: &str) -> Result<Value, Error> {
    let text = std::str::from_utf8(bytes).map_err(|_| refuse("invalid launcher output"))?;
    let mut lines = text.lines();
    if lines.next() != Some("made ext4 with mkfs.ext4 in 1073741824 bytes")
        || !mount.bytes().all(|b| b.is_ascii_digit())
        || mount.is_empty()
    {
        return Err(refuse("missing ext4 provisioning"));
    }
    let report = transport(text)?;
    let roots = ["KEEP_TEST_SCRATCH_ROOT", "TMPDIR"];
    for root in roots {
        let line = lines
            .next()
            .ok_or_else(|| refuse("missing initial mount"))?;
        if !line.starts_with(&format!("observed {root}: type=ext4 "))
            || !line.contains(&format!(" mount-id={mount} source=/dev/loop"))
        {
            return Err(refuse("unverified initial placement"));
        }
    }
    let changed = match lines.next() {
        Some("the mount table changed during the campaign") => true,
        Some("the mount table did not change during the campaign") => false,
        _ => return Err(refuse("missing mount table observation")),
    };
    let mut directories = Vec::new();
    for root in roots {
        let suffix = lines
            .next()
            .and_then(|s| s.strip_prefix(&format!("{root} is still mount-id={mount} device=")))
            .and_then(|s| s.split_once(" inode="))
            .ok_or_else(|| refuse("missing final placement"))?;
        let device = suffix
            .0
            .parse::<u64>()
            .map_err(|_| refuse("invalid device"))?;
        let inode = suffix
            .1
            .parse::<u64>()
            .map_err(|_| refuse("invalid inode"))?;
        directories.push(json!({"variable":root,"device":device,"inode":inode}));
    }
    if !matches!(
        lines.next(),
        Some("KEEP_TEST_SCRATCH_ROOT was not used" | "KEEP_TEST_SCRATCH_ROOT was used")
    ) || lines.next() != Some("TMPDIR was used")
        || !lines.next().is_some_and(|s| s.starts_with("released "))
        || lines.next().is_some()
    {
        return Err(refuse("missing post-run use or release"));
    }
    Ok(
        json!({"report":report,"kind":"ext4","formatter":"mkfs.ext4","mount_id":mount,"mount_table_changed":changed,
        "final_directories":directories,"used":"TMPDIR","cleanup":"released","exit":0}),
    )
}

#[cfg(test)]
mod tests {
    use super::super::super::assert_refusal;
    use super::observe;
    #[test]
    fn final_placement_use_and_release_are_required() -> Result<(), Box<dyn std::error::Error>> {
        let report = "made ext4 with mkfs.ext4 in 1073741824 bytes\n\
            observed KEEP_TEST_SCRATCH_ROOT: type=ext4 mount-point=/tmp/keep-fs-71-0/m mount-id=13 source=/dev/loop7 image=/tmp/keep-fs-71-0/image mount-options=rw,nosuid,nodev,relatime filesystem-options=rw\n\
            observed TMPDIR: type=ext4 mount-point=/tmp/keep-fs-71-0/m mount-id=13 source=/dev/loop7 image=/tmp/keep-fs-71-0/image mount-options=rw,nosuid,nodev,relatime filesystem-options=rw\n\
            the mount table did not change during the campaign\n\
            KEEP_TEST_SCRATCH_ROOT is still mount-id=13 device=8 inode=15\n\
            TMPDIR is still mount-id=13 device=8 inode=16\n\
            KEEP_TEST_SCRATCH_ROOT was not used\nTMPDIR was used\nreleased /tmp/keep-fs-71-0\n";
        let projected = observe(report.as_bytes(), "13")?;
        assert!(!projected.to_string().contains("/tmp"));
        assert_refusal(
            observe(report.replace("/tmp", "/private").as_bytes(), "13"),
            "unexpected launcher path",
        );
        for part in ["TMPDIR was used", "TMPDIR is still", "released"] {
            let cause = if part == "TMPDIR is still" {
                "missing final placement"
            } else {
                "missing post-run use or release"
            };
            assert_refusal(
                observe(report.replace(part, "missing").as_bytes(), "13"),
                cause,
            );
        }
        assert_refusal(
            observe(report.as_bytes(), "19"),
            "unverified initial placement",
        );
        Ok(())
    }
}
