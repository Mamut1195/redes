use super::*;
use crate::storage::DiskStorage;

fn placement() -> Placement {
    Placement {
        west: 758_000.0,
        north: 9_797_000.0,
        px_x: 0.5,
        px_y: 0.5,
    }
}

/// A picture whose every pixel says where it is, with a transparent band on the right.
fn labelled(width: u32, height: u32, transparent_from_x: u32) -> RgbaImage {
    RgbaImage::from_fn(width, height, |x, y| {
        let a = if x >= transparent_from_x { 0 } else { 255 };
        image::Rgba([
            (x % 251) as u8,
            (y % 241) as u8,
            ((x + y) % 7) as u8 * 30,
            a,
        ])
    })
}

fn temp_project(name: &str) -> PathBuf {
    let dir = crate::scratch::scratch_dir(&format!("orto-{name}"));
    dir.join("p.redes")
}

fn stored(name: &str, image: RgbaImage) -> (PathBuf, OrthoStore) {
    let project = temp_project(name);
    let built = build_pyramid(image, placement()).unwrap();
    let cited = store(&DiskStorage, &project, &built).unwrap();
    let path = path_beside(&project, &cited.blake3);
    let store = OrthoStore::open(&DiskStorage, &path, &cited.blake3).unwrap();
    (project, store)
}

#[test]
fn the_pyramid_halves_down_to_one_tile() {
    let built = build_pyramid(labelled(600, 300, 600), placement()).unwrap();
    let sizes: Vec<(u32, u32)> = built
        .index
        .levels
        .iter()
        .map(|l| (l.width, l.height))
        .collect();
    assert_eq!(sizes, vec![(600, 300), (300, 150), (150, 75)]);
    assert_eq!(built.index.tile_count(), 3 * 2 + 2 + 1);
    assert_eq!(
        built.index.root(),
        PhotoTile {
            level: 2,
            tx: 0,
            ty: 0
        }
    );
    assert_eq!(
        built.index.extent(),
        [758_000.0, 9_796_850.0, 758_300.0, 9_797_000.0]
    );
}

/// A tile with transparent pixels goes as PNG: its inner square and the border taken from the
/// neighbour come back exactly.
#[test]
fn a_tile_carries_its_neighbours_border_exactly() {
    let source = labelled(600, 300, 590);
    let (_, store) = stored("borde", source.clone());
    let t = PhotoTile {
        level: 0,
        tx: 1,
        ty: 0,
    };
    let tile = store.read_tile(t).unwrap().expect("not empty");
    for (x, y) in [(0, 0), (3, 3), (4, 4), (100, 200), (263, 263)] {
        let sx = (256 + x) as i64 - 4;
        let sy = y as i64 - 4;
        let expected = if sx < 0 || sy < 0 || sx >= 600 || sy >= 300 {
            [0; 4]
        } else {
            source.get_pixel(sx as u32, sy as u32).0
        };
        assert_eq!(tile.get_pixel(x, y).0, expected, "({x}, {y})");
    }
}

#[test]
fn an_opaque_tile_goes_as_jpeg_close_to_the_source() {
    let smooth = RgbaImage::from_fn(300, 300, |x, y| {
        image::Rgba([(x / 2) as u8, (y / 2) as u8, 128, 255])
    });
    let built = build_pyramid(smooth.clone(), placement()).unwrap();
    let first = built.index.entry(PhotoTile {
        level: 0,
        tx: 0,
        ty: 0,
    });
    // The first tile's border reaches past the image edge (transparent): PNG. An inner square of
    // an opaque image would be JPEG; check the codec of a tile fully inside a larger image.
    assert_eq!(first.unwrap().codec, TileCodec::Png);
    let big = RgbaImage::from_fn(800, 800, |x, y| {
        image::Rgba([(x / 4) as u8, (y / 4) as u8, 128, 255])
    });
    let (_, store) = stored("jpeg", big.clone());
    let inner = PhotoTile {
        level: 0,
        tx: 1,
        ty: 1,
    };
    assert_eq!(store.index.entry(inner).unwrap().codec, TileCodec::Jpeg);
    let tile = store.read_tile(inner).unwrap().unwrap();
    let mut worst = 0i32;
    for y in 0..SLOT_PX {
        for x in 0..SLOT_PX {
            let s = big.get_pixel(256 - 4 + x, 256 - 4 + y).0;
            let t = tile.get_pixel(x, y).0;
            for k in 0..3 {
                worst = worst.max((i32::from(s[k]) - i32::from(t[k])).abs());
            }
            assert_eq!(t[3], 255);
        }
    }
    assert!(
        worst <= 6,
        "JPEG at quality 90 stays within a few levels: {worst}"
    );
}

#[test]
fn a_transparent_tile_stores_nothing_and_draws_nothing() {
    let (_, store) = stored("vacia", labelled(600, 300, 256));
    let empty = PhotoTile {
        level: 0,
        tx: 2,
        ty: 0,
    };
    assert!(store.index.is_empty(empty));
    assert_eq!(store.read_tile(empty).unwrap(), None);
    assert!(!store.index.is_empty(PhotoTile {
        level: 0,
        tx: 0,
        ty: 0
    }));
}

#[test]
fn halving_weights_the_colour_by_alpha() {
    let mut four = RgbaImage::new(2, 2);
    four.put_pixel(0, 0, image::Rgba([200, 0, 0, 255]));
    four.put_pixel(1, 0, image::Rgba([200, 0, 0, 255]));
    four.put_pixel(0, 1, image::Rgba([200, 0, 0, 255]));
    four.put_pixel(1, 1, image::Rgba([0, 0, 0, 0]));
    let half = halve(&four);
    assert_eq!(half.get_pixel(0, 0).0, [200, 0, 0, 191]);
    let odd = halve(&RgbaImage::from_pixel(3, 1, image::Rgba([10, 20, 30, 255])));
    assert_eq!(odd.dimensions(), (2, 1));
    assert_eq!(
        odd.get_pixel(1, 0).0,
        [10, 20, 30, 64],
        "past the edge is transparent"
    );
}

#[test]
fn a_damaged_or_foreign_file_is_refused() {
    let project = temp_project("danada");
    let built = build_pyramid(labelled(300, 300, 200), placement()).unwrap();
    let cited = store(&DiskStorage, &project, &built).unwrap();
    let path = path_beside(&project, &cited.blake3);
    let err = OrthoStore::open(&DiskStorage, &path, &"0".repeat(64)).unwrap_err();
    assert!(
        err.code() == crate::error::ErrorCode::OrthophotoInvalid
            && err.to_string().contains("otra ortofoto"),
        "{err}"
    );
    let mut bytes = std::fs::read(&path).unwrap();
    let last = bytes.len() - 10;
    bytes[last] ^= 0x55;
    std::fs::write(&path, &bytes).unwrap();
    let store = OrthoStore::open(&DiskStorage, &path, &cited.blake3).expect("the index is intact");
    let damaged = (0..store.index.levels[0].tiles_x * store.index.levels[0].tiles_y)
        .map(|i| PhotoTile {
            level: 0,
            tx: i % 2,
            ty: i / 2,
        })
        .chain([store.index.root()])
        .filter_map(|t| store.read_tile(t).err())
        .next()
        .expect("the damaged tile is caught by its hash");
    assert_eq!(
        damaged.code(),
        crate::error::ErrorCode::OrthophotoInvalid,
        "{damaged}"
    );
    bytes[60] ^= 0x55;
    std::fs::write(&path, &bytes).unwrap();
    let err = OrthoStore::open(&DiskStorage, &path, &cited.blake3).unwrap_err();
    assert!(err.to_string().contains("dañado"), "{err}");
    std::fs::remove_file(&path).unwrap();
    let err = OrthoStore::open(&DiskStorage, &path, &cited.blake3).unwrap_err();
    assert!(err.to_string().contains("falta el archivo"), "{err}");
}

#[test]
fn the_coarse_image_samples_the_photo_in_linear_light() {
    let grey = RgbaImage::from_pixel(1000, 600, image::Rgba([188, 188, 188, 255]));
    let (_, store) = stored("gruesa", grey);
    let coarse = store.coarse(300).expect("composed");
    assert_eq!(coarse.image.dimensions(), (250, 150));
    assert_eq!(coarse.placement.px_x, 2.0);
    let inside = coarse.sample(758_100.0, 9_796_900.0);
    assert!((inside[0] - srgb_to_linear(188)).abs() < 1e-3 && inside[3] > 0.99);
    assert_eq!(
        coarse.sample(757_990.0, 9_796_900.0),
        [0.0; 4],
        "west of it"
    );
}

#[test]
fn stale_files_go_and_a_copy_lands_beside_another_project() {
    let project = temp_project("copia");
    let a = store(
        &DiskStorage,
        &project,
        &build_pyramid(labelled(300, 300, 300), placement()).unwrap(),
    )
    .unwrap();
    let b = store(
        &DiskStorage,
        &project,
        &build_pyramid(labelled(300, 300, 100), placement()).unwrap(),
    )
    .unwrap();
    remove_stale(&DiskStorage, &project, Some(&b.blake3));
    assert!(!path_beside(&project, &a.blake3).exists());
    assert!(path_beside(&project, &b.blake3).exists());
    let other = temp_project("copia-destino").with_file_name("q.redes");
    let from =
        OrthoStore::open(&DiskStorage, &path_beside(&project, &b.blake3), &b.blake3).unwrap();
    let name = place_beside(&DiskStorage, &other, &b, Some(&from))
        .unwrap()
        .expect("copied");
    assert_eq!(name, file_name(&other, &b.blake3));
    assert!(OrthoStore::open(&DiskStorage, &path_beside(&other, &b.blake3), &b.blake3).is_ok());
}

/// F15-08b: the pyramid is written, opened, read tile by tile, copied and cleaned in a storage
/// without the disk.
#[test]
fn the_pyramid_lives_in_a_storage_without_the_disk() {
    use crate::storage::Storage;
    let storage = crate::storage::MemoryStorage::new();
    let project = Path::new("obra/p.redes");
    let built = build_pyramid(labelled(600, 300, 500), placement()).unwrap();
    let cited = store(&storage, project, &built).unwrap();
    let path = path_beside(project, &cited.blake3);
    assert_eq!(storage.len(&path).unwrap(), cited.bytes);
    let opened = OrthoStore::open(&storage, &path, &cited.blake3).unwrap();
    let root = opened.index.root();
    let tile = opened
        .read_tile(root)
        .unwrap()
        .expect("the root has pixels");
    assert_eq!(tile.dimensions(), (SLOT_PX, SLOT_PX));
    let other = Path::new("copia/q.redes");
    let name = place_beside(&storage, other, &cited, Some(&opened))
        .unwrap()
        .expect("copied");
    assert_eq!(name, file_name(other, &cited.blake3));
    assert_eq!(
        storage.get(&path_beside(other, &cited.blake3)),
        storage.get(&path)
    );
    remove_stale(&storage, project, None);
    assert!(!storage.exists(&path));
    assert!(storage.exists(&path_beside(other, &cited.blake3)));
}

/// Audit DAT-06: an orthophoto file with the right header and a cut body is written again by the
/// next store, and copied again over a cut copy beside another project.
#[test]
fn a_photo_file_with_a_cut_body_is_written_again() {
    use crate::storage::Storage;
    let storage = crate::storage::MemoryStorage::new();
    let project = Path::new("obra/p.redes");
    let built = build_pyramid(labelled(600, 300, 500), placement()).unwrap();
    let cited = store(&storage, project, &built).unwrap();
    let path = path_beside(project, &cited.blake3);
    let whole = storage.read(&path).unwrap();
    let cut = &whole[..whole.len() - 100];

    storage.write(&path, cut).unwrap();
    store(&storage, project, &built).unwrap();
    assert_eq!(
        storage.len(&path).unwrap(),
        cited.bytes,
        "store kept the cut file"
    );

    let other = Path::new("copia/q.redes");
    let target = path_beside(other, &cited.blake3);
    storage.write(&target, cut).unwrap();
    let opened = OrthoStore::open(&storage, &path, &cited.blake3).unwrap();
    place_beside(&storage, other, &cited, Some(&opened))
        .unwrap()
        .expect("copied");
    assert_eq!(
        storage.len(&target).unwrap(),
        cited.bytes,
        "place_beside kept the cut copy"
    );
}
