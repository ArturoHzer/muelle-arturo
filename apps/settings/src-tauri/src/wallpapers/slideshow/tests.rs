use super::*;
use crate::wallpapers::tests::{Directory, fetch};
use std::cell::Cell;
mod desktop;

#[test]
fn intervals_are_bounded_and_unknown_values_cannot_reach_windows() {
    for minutes in INTERVALS {
        assert_eq!(interval(minutes), Ok(minutes * 60_000));
    }
    for minutes in [0, 11, 15, 30, 60, 1440, u32::MAX] {
        assert!(interval(minutes).is_err());
    }
}

#[test]
fn only_the_gallery_source_is_owned_not_other_windows_slideshows() {
    let root = Path::new(r"C:\Users\User\AppData\Local\Muelle\Wallpapers");
    assert!(owns(root, &[root.to_path_buf()]));
    assert!(owns(
        root,
        &[root.join("desktop-01.jpg"), root.join("desktop-24.jpg")]
    ));
    assert!(!owns(root, &[]));
    for path in [
        root.join("other.jpg"),
        root.join("../desktop-01.jpg"),
        PathBuf::from(r"C:\Photos\desktop-01.jpg"),
    ] {
        assert!(!owns(root, &[root.join("desktop-01.jpg"), path]));
    }
}

#[test]
fn partial_downloads_never_activate_and_retry_reuses_verified_images_offline() -> Result<(), String>
{
    let root = Directory::new();
    let downloads = Cell::new(0);
    let result = prepare(
        &root.0,
        |asset, file| {
            downloads.set(downloads.get() + 1);
            if asset.id == 3 {
                return Err("offline".into());
            }
            fetch(asset, file)
        },
        |_| panic!("must not activate a partial gallery"),
    );
    assert_eq!(result, Err("offline".into()));
    assert_eq!(downloads.get(), 3);
    let activated = Cell::new(false);
    prepare(
        &root.0,
        |asset, file| {
            assert!(asset.id >= 3, "verified downloads must be reused");
            fetch(asset, file)
        },
        |paths| {
            assert_eq!(paths.len(), catalog::all()?.len());
            assert!(owns(&root.0, paths));
            activated.set(true);
            Ok(())
        },
    )?;
    assert!(activated.get());
    prepare(
        &root.0,
        |_, _| panic!("offline cache must not fetch"),
        |_| Ok(()),
    )?;
    Ok(())
}

#[test]
fn native_shell_array_round_trips_only_verified_catalog_files_without_changing_windows()
-> Result<(), String> {
    let _apartment = Apartment::new()?;
    let root = Directory::new();
    prepare(&root.0, fetch, |paths| {
        let items = shell_items(paths)?;
        let read = items_paths(&items)?;
        assert_eq!(read.len(), paths.len());
        for (actual, expected) in read.iter().zip(paths) {
            assert!(
                actual
                    .to_string_lossy()
                    .eq_ignore_ascii_case(&expected.to_string_lossy())
            );
        }
        assert!(owns(&root.0, &read));
        Ok(())
    })
}

#[test]
fn persistent_windows_images_reuse_an_old_cache_without_network_or_deleting_other_files()
-> Result<(), String> {
    let old = Directory::new();
    let persistent = Directory::new();
    let asset = entry(1)?;
    let cached = cache::materialize(asset, &old.0, fetch)?;
    let current = cache::materialize(asset, &persistent.0, |asset, output| {
        assert!(cache::copy_cached(asset, &old.0, output)?);
        Ok(())
    })?;
    assert_eq!(
        std::fs::read(cached).map_err(|error| error.to_string())?,
        std::fs::read(&current).map_err(|error| error.to_string())?
    );
    // Removing the ordinary app cache cannot break Windows' persistent source.
    drop(old);
    cache::materialize(asset, &persistent.0, |_, _| {
        panic!("verified source is offline")
    })?;
    Ok(())
}
