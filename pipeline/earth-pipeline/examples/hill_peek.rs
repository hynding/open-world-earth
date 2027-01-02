//! Scratch.
use ow_built::BuiltTile;
fn main() {
    let mut found = Vec::new();
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, out)
            } else {
                out.push(p)
            }
        }
    }
    let mut files = Vec::new();
    walk(std::path::Path::new("data/tiles/built"), &mut files);
    for f in files {
        let Ok(b) = std::fs::read(&f) else { continue };
        let Ok(t) = BuiltTile::decode(&b) else {
            continue;
        };
        if t.id.level != 15 {
            continue;
        }
        for b in &t.buildings {
            let Some(s) = &b.stilts else { continue };
            let Some(d) = s.deck else {
                found.push((0.0, 0.0, 0.0, 0.0, b.style));
                continue;
            };
            let d = d as usize;
            let n = b.footprint.len();
            let (p, q) = (b.footprint[d], b.footprint[(d + 1) % n]);
            let c = p.latitude_deg.to_radians().cos();
            let w = (
                (q.longitude_deg - p.longitude_deg) * c,
                q.latitude_deg - p.latitude_deg,
            );
            let l = w.0.hypot(w.1);
            let turn = if ow_built::signed_area_m2(
                &b.footprint
                    .iter()
                    .map(|p| ((p.longitude_deg + 118.5) * c, p.latitude_deg - 34.0))
                    .collect::<Vec<_>>(),
            ) < 0.0
            {
                -1.0
            } else {
                1.0
            };
            let out = (w.1 / l * turn, -w.0 / l * turn);
            let m = (
                (p.longitude_deg + q.longitude_deg) / 2.0,
                (p.latitude_deg + q.latitude_deg) / 2.0,
            );
            let at = (m.1 + out.1 * 16.0 / 110900.0, m.0 + out.0 * 16.0 / 92400.0);
            let facing = (-out.0).atan2(-out.1).to_degrees();
            found.push((
                s.under_m[d].min(s.under_m[(d + 1) % n]),
                at.0,
                at.1,
                facing,
                b.style,
            ));
        }
    }
    let decks = found.iter().filter(|f| f.0 > 0.0).count();
    println!("{} on stilts, {decks} with decks", found.len());
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    for w in found.iter().take(decks).step_by((decks / 25).max(1)) {
        println!("{:.1} {:.6},{:.6},{:.0} {:?}", w.0, w.1, w.2, w.3, w.4);
    }
}
