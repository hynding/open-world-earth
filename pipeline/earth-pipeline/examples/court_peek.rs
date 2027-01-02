//! Scratch.
use earth_pipeline::sources::overture::{Box2, Overture, collections, column};
use earth_pipeline::wkb::{Shape, read};
use earth_table_parquet::Value;
use std::path::Path;
fn main() {
    let area = Box2 {
        west: -118.6,
        south: 33.98,
        east: -118.44,
        north: 34.13,
    };
    let o = Overture::new("2024-12-18-0", Path::new("data/cache"));
    let k = (34.05f64.to_radians().cos() * 111320.0, 110920.0);
    let flat = |r: &Vec<(f64, f64)>| {
        r.iter()
            .map(|p| ((p.0 + 118.52) * k.0, (p.1 - 34.05) * k.1))
            .collect::<Vec<_>>()
    };
    let areaof = |r: &[(f64, f64)]| {
        let mut s = 0.0;
        for i in 0..r.len() {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            s += a.0 * b.1 - b.0 * a.1;
        }
        s.abs() / 2.0
    };
    let mut out = vec![];
    for part in collections::BUILDINGS {
        for row in o
            .rows(
                part,
                &area,
                &["id", "geometry", "class", "subtype", "height", "names"],
            )
            .unwrap_or_default()
        {
            let Some(Shape::Areas(areas)) = column(&row, "geometry")
                .and_then(Value::as_bytes)
                .and_then(read)
            else {
                continue;
            };
            for rings in areas {
                if rings.len() > 1 {
                    for h in &rings[1..] {
                        let f = flat(h);
                        let c = h[0];
                        out.push((
                            areaof(&f),
                            areaof(&flat(&rings[0])),
                            rings.len() - 1,
                            c,
                            column(&row, "class")
                                .and_then(Value::as_str)
                                .unwrap_or("-")
                                .to_owned(),
                            column(&row, "subtype")
                                .and_then(Value::as_str)
                                .unwrap_or("-")
                                .to_owned(),
                            h.len(),
                        ));
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("{} holes", out.len());
    for t in [5.0, 10.0, 20.0, 40.0, 80.0, 200.0, 1000.0] {
        println!("over {t}: {}", out.iter().filter(|o| o.0 > t).count());
    }
    for o in out.iter() {
        println!(
            "C {:.0} of {:.0} n{} {:.6},{:.6} {} {} {}",
            o.0, o.1, o.2, o.3.1, o.3.0, o.4, o.5, o.6
        );
    }
    let mut n = 0;
    let mut ways = vec![];
    for row in o
        .rows(
            collections::SEGMENTS,
            &area,
            &[
                "id",
                "geometry",
                "class",
                "subclass",
                "road_flags",
                "road_surface",
                "width_rules",
                "names",
            ],
        )
        .unwrap()
    {
        let class = column(&row, "class")
            .and_then(Value::as_str)
            .unwrap_or("-")
            .to_owned();
        let flags = format!("{:?}", column(&row, "road_flags"));
        if let Some(Shape::Lines(l)) = column(&row, "geometry")
            .and_then(Value::as_bytes)
            .and_then(read)
        {
            for l in l {
                let f = flat(&l);
                let len: f64 = f
                    .windows(2)
                    .map(|p| (p[0].0 - p[1].0).hypot(p[0].1 - p[1].1))
                    .sum();
                if class == "steps" {
                    n += 1;
                    println!(
                        "S {len:.1} {:.6},{:.6} {:.6},{:.6} {} {}",
                        l[0].1,
                        l[0].0,
                        l[l.len() - 1].1,
                        l[l.len() - 1].0,
                        l.len(),
                        if flags.contains("is_") { &flags } else { "" }
                    );
                }
                if flags.contains("tunnel") || flags.contains("covered") || flags.contains("indoor")
                {
                    ways.push((class.clone(), l[0], len, flags.clone()));
                }
            }
        }
    }
    println!("{n} steps");
    for w in ways {
        println!(
            "T {} {:.6},{:.6} {:.0} {}",
            w.0,
            w.1.1,
            w.1.0,
            w.2,
            &w.3.replace("Text", "").replace("Record", "")
        );
    }
}
