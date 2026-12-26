//! This module owns binding the opened case store to the provisioned mount.

use super::super::production_protocol::fixture::{BUNDLE_CATALOG_NAME, BUNDLE_SEGMENT_NAME};
use super::{Attempt, Error, MountObservation, io_error};
use serde_json::{Value, json};
use std::{fs::File, io, path::Path};

pub(super) fn provision(mount: &MountObservation) -> Result<Value, Error> {
    let observed = std::env::var("KEEP_CAMPAIGN_PLACEMENT").unwrap_or_default();
    if mount.image.is_none() || !matches_placement(&observed, &mount.id) {
        return Err(io_error(io::Error::other(
            "missing or mismatched provisioned ext4 loop placement",
        )));
    }
    Ok(
        json!({"kind":"ext4","tool":"mkfs.ext4","loop":true,"mount_id":mount.id,"image_bytes":1_073_741_824}),
    )
}

fn matches_placement(record: &str, id: &str) -> bool {
    record == format!("ext4:mkfs.ext4:{id}:1073741824")
}

impl Attempt<'_> {
    pub(super) fn placement(&mut self, store: &Path) -> Result<(), Error> {
        let mut opened = Vec::new();
        for (label, path) in [
            ("store", store.to_owned()),
            ("retention", store.join("retention")),
            ("catalog", store.join("catalogs").join(BUNDLE_CATALOG_NAME)),
            ("segment", store.join("segments").join(BUNDLE_SEGMENT_NAME)),
            ("head", store.join("HEAD")),
        ] {
            let handle = File::open(path).map_err(io_error)?;
            let mount = MountObservation::of_opened(&handle).map_err(io_error)?;
            let same = self.run.mount.as_ref() == Some(&mount.id)
                && mount.filesystem_type == "ext4"
                && mount.image.is_some();
            opened.push(json!({"object":label,"mount_id":mount.id,"driver":mount.filesystem_type}));
            if !same {
                self.attach("opened", Value::Array(opened))?;
                return Err(io_error(io::Error::other(
                    "case fixture left provisioned filesystem",
                )));
            }
        }
        self.attach("opened", Value::Array(opened))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn another_mount_or_an_ext2_image_cannot_supply_the_placement() {
        assert!(super::matches_placement(
            "ext4:mkfs.ext4:12:1073741824",
            "12"
        ));
        assert!(!super::matches_placement(
            "ext4:mkfs.ext4:12:1073741824",
            "34"
        ));
        assert!(!super::matches_placement(
            "ext2:mkfs.ext2:12:1073741824",
            "12"
        ));
    }
}
