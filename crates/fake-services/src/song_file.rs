//! An encrypted song as Apple Music serves it: a fragmented MP4 whose samples only a CDM, here a
//! fake one, can read.

/// What a sample's bytes are "encrypted" with, as the fake CDM of `widevine` decrypts them.
pub const MASK: u8 = 0x5a;

/// The key id the encrypted songs name.
pub const KEY_ID: [u8; 16] = *b"made-up-key-id-1";

/// A box: its 32-bit size, its type, its body (ISO/IEC 14496-12 §4.2).
fn boxed(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let size = u32::try_from(8 + body.len()).expect("a small box");
    [&size.to_be_bytes()[..], kind, body].concat()
}

/// A full box: version 0, `flags`, then `body`.
fn full_box(kind: &[u8; 4], flags: u32, body: &[u8]) -> Vec<u8> {
    boxed(kind, &[&flags.to_be_bytes()[..], body].concat())
}

/// The movie box of one AAC track at 44.1 kHz, protected `cenc` (ISO/IEC 23001-7) with
/// [`KEY_ID`] and 16-byte IVs.
fn encrypted_movie() -> Vec<u8> {
    let tkhd = [&[0; 8][..], &1u32.to_be_bytes(), &[0; 68]].concat();
    let mdhd = [&[0; 8][..], &44_100u32.to_be_bytes(), &[0; 8]].concat();
    let tenc = [&[0, 0, 1, 16][..], &KEY_ID].concat();
    let sinf = boxed(
        b"sinf",
        &[
            boxed(b"frma", b"mp4a"),
            full_box(
                b"schm",
                0,
                &[&b"cenc"[..], &0x0001_0000u32.to_be_bytes()].concat(),
            ),
            boxed(b"schi", &full_box(b"tenc", 0, &tenc)),
        ]
        .concat(),
    );
    let enca = [&[0; 6][..], &1u16.to_be_bytes(), &[0; 20], &sinf].concat();
    let stsd = full_box(
        b"stsd",
        0,
        &[&1u32.to_be_bytes()[..], &boxed(b"enca", &enca)].concat(),
    );
    let mdia = boxed(
        b"mdia",
        &[
            full_box(b"mdhd", 0, &mdhd),
            boxed(b"minf", &boxed(b"stbl", &stsd)),
        ]
        .concat(),
    );
    let trak = boxed(b"trak", &[full_box(b"tkhd", 7, &tkhd), mdia].concat());
    let trex = [1u32, 1, 0, 0, 0].map(u32::to_be_bytes).concat();
    let mvex = boxed(b"mvex", &full_box(b"trex", 0, &trex));
    boxed(b"moov", &[trak, mvex].concat())
}

/// A fragment of `count` samples of `size` bytes, each sample 1024 frames long, with an IV
/// of its own, its data counted from its `moof`.
fn fragment(sequence: u32, count: u32, size: u32) -> Vec<u8> {
    // Default-base-is-moof, a default duration and a default size.
    let tfhd = full_box(
        b"tfhd",
        0x02_0018,
        &[1u32, 1024, size].map(u32::to_be_bytes).concat(),
    );
    let ivs: Vec<u8> = (0..count).flat_map(|n| [n as u8; 16]).collect();
    let senc = full_box(b"senc", 0, &[&count.to_be_bytes()[..], &ivs].concat());
    let mfhd = full_box(b"mfhd", 0, &sequence.to_be_bytes());
    // The trun is 20 bytes: its header, its count and its data offset.
    let moof_size = 8 + mfhd.len() + 8 + tfhd.len() + 20 + senc.len();
    let data_offset = u32::try_from(moof_size + 8).expect("a small moof");
    let trun = full_box(
        b"trun",
        0x1,
        &[count, data_offset].map(u32::to_be_bytes).concat(),
    );
    let moof = boxed(
        b"moof",
        &[mfhd, boxed(b"traf", &[tfhd, trun, senc].concat())].concat(),
    );
    let mdat = boxed(b"mdat", &vec![0; (count * size) as usize]);
    [moof, mdat].concat()
}

/// A track of `fragments` fragments of `per_fragment` samples of `size` bytes, as a
/// download brings it, its samples "encrypted" by XOR with [`MASK`]; and what a player should
/// read of it once they are again: made to read as a plain MP4, each byte of a
/// sample its offset modulo 251.
pub fn encrypted_track(fragments: u32, per_fragment: u32, size: u32) -> (Vec<u8>, Vec<u8>) {
    let mut file = encrypted_movie();
    for sequence in 1..=fragments {
        file.extend(fragment(sequence, per_fragment, size));
    }
    let (movie, samples) = cenc::index(&file).expect("the test track indexes");
    let mut clear = file.clone();
    cenc::make_clear(&mut clear, &movie, &samples);
    for sample in samples.iter() {
        for at in sample.offset..sample.offset + sample.size {
            clear[at] = (at % 251) as u8;
            file[at] = clear[at] ^ MASK;
        }
    }
    (file, clear)
}
