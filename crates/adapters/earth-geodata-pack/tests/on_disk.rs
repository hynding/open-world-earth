//! A pack on a real disk, read through the desktop's file storage.

#![allow(clippy::unwrap_used)]

use earth_geodata_pack::{PackedTiles, open_tiles, pack};
use earth_platform_native::FileStorage;
use ow_port_geodata::{GeodataPort, TileAddress};
use ow_tile_store::{index_path, tile_path};

fn address(level: u8, x: u32, y: u32) -> TileAddress {
    TileAddress {
        layer: "terrain".to_owned(),
        state: "base".to_owned(),
        level,
        x,
        y,
    }
}

#[test]
fn a_pack_file_is_read_by_ranges_from_a_folder() {
    let folder = std::env::temp_dir().join(format!("earth-pack-test-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let files: Vec<(String, Vec<u8>)> = (0..200u32)
        .map(|n| {
            (
                tile_path(&address(9, n, n * 3)),
                vec![(n % 251) as u8; 1_000 + n as usize],
            )
        })
        .chain([(index_path("terrain", "base"), b"the index".to_vec())])
        .collect();
    std::fs::write(folder.join("region.owpk"), pack(&files).unwrap()).unwrap();

    let location = folder.join("region.owpk");
    let mut tiles = open_tiles(location.to_str().unwrap(), |store| {
        Box::new(FileStorage::read_only(store))
    });
    let index = tiles.request_index("terrain", "base");
    let asked: Vec<_> = (0..200u32)
        .map(|n| (n, tiles.request(address(9, n, n * 3), n as f32)))
        .collect();
    // Files are read on other threads; the answers come over later polls.
    let mut indexes = Vec::new();
    let mut answers = Vec::new();
    for _ in 0..2_000 {
        indexes.extend(tiles.poll_indexes());
        answers.extend(tiles.poll());
        if tiles.pending() == 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(indexes[0].id, index);
    assert_eq!(indexes[0].result.as_deref(), Ok(b"the index".as_slice()));
    assert_eq!(answers.len(), 200);
    for (n, id) in asked {
        let answer = answers.iter().find(|answer| answer.id == id).unwrap();
        assert_eq!(
            answer.result.as_deref(),
            Ok(vec![(n % 251) as u8; 1_000 + n as usize].as_slice())
        );
    }

    let mut again = PackedTiles::open(
        Box::new(FileStorage::read_only(folder.to_str().unwrap())),
        "region.owpk",
    );
    for _ in 0..2_000 {
        again.poll();
        if again.file_count().is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(again.file_count(), Some(201));
    std::fs::remove_dir_all(&folder).unwrap();
}
