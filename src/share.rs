//! PP1 stores the design only. A short checksum catches clipboard mistakes.
use crate::model::{Design, LIMITS, Layer};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};

pub fn encode(d: &Design) -> String {
    let mut bytes = [0u8; 28];
    for (i, l) in d.layers.iter().enumerate() {
        bytes[i * 4..i * 4 + 3].copy_from_slice(&l.rgb.to_be_bytes()[1..]);
        bytes[i * 4 + 3] = l.alpha as u8 | ((l.on as u8) << 7);
        bytes[24] |= (l.shape as u8) << (2 * i);
    }
    bytes[16..24].copy_from_slice(&d.v.map(|x| x as u8));
    bytes[25] = d.arms | ((d.v[3] >> 8) as u8) << 4;
    let check = crc32fast::hash(&bytes[..26]) as u16;
    bytes[26..].copy_from_slice(&check.to_be_bytes());
    format!("PP1-{}", B64.encode(bytes))
}

pub fn decode(code: &str) -> Option<Design> {
    let data = code.trim().strip_prefix("PP1-")?;
    if data.len() != 38 {
        return None;
    }
    let b: [u8; 28] = B64.decode(data).ok()?.try_into().ok()?;
    if crc32fast::hash(&b[..26]) as u16 != u16::from_be_bytes([b[26], b[27]]) {
        return None;
    }
    let arms = b[25] & 15;
    let mut v = std::array::from_fn(|i| b[i + 16] as i32);
    v[3] |= (b[25] as i32 >> 4) << 8;
    let layers = std::array::from_fn(|i| Layer {
        on: b[i * 4 + 3] & 128 != 0,
        alpha: (b[i * 4 + 3] & 127) as i32,
        rgb: u32::from_be_bytes([0, b[i * 4], b[i * 4 + 1], b[i * 4 + 2]]),
        shape: ((b[24] >> (2 * i)) & 3) as usize,
    });
    if arms == 0
        || v.iter()
            .zip(LIMITS)
            .any(|(x, (min, max))| !(min..=max).contains(x))
        || layers.iter().any(|l| l.alpha > 100 || l.shape > 2)
    {
        return None;
    }
    Some(Design { arms, v, layers })
}

#[test]
fn round_trip_and_reject_invalid_codes() {
    for p in crate::model::Config::default().presets {
        let mut d = p.design;
        d.v[3] = 359;
        d.layers[2].shape = 2;
        let code = encode(&d);
        assert_eq!(decode(&format!(" {code}\n")), Some(d.clone()));
        let mut broken = code.clone();
        broken.replace_range(9..10, if &code[9..10] == "A" { "B" } else { "A" });
        assert_eq!(decode(&broken), None);
        assert_eq!(decode(&code[..40]), None);
        d.v[3] = 360;
        assert_eq!(decode(&encode(&d)), None);
    }
}
