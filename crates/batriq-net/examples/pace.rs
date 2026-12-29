//! How long one picture of the map takes, with made-up things: `pace [folder for pictures]`.
use batriq_net::body::World;
use batriq_net::{Feed, Form, Ink, IsleIn, Mark, NodeIn, Pulse, names, paint::Painter};
use std::time::Instant;

fn main() {
    let dir = std::env::args().nth(1);
    for (members, all, size, by) in [
        (1, 60, (1240, 640), 1.0),
        (3, 60, (1240, 640), 1.0),
        (3, 1000, (1440, 760), 1.0),
        (3, 10_000, (1440, 760), 1.0),
        (3, 10_000, (1440, 760), 3.0),
        (10, 10_000, (1920, 940), 1.0),
    ] {
        let forms = [Form::Claude, Form::Chatgpt, Form::Gemini, Form::Team];
        let mut f = Feed { isles: vec![IsleIn::default()], rays: (7, 12), ..Default::default() };
        let each = all / members;
        for i in 0..members {
            f.isles.push(IsleIn { id: i.to_string(), form: forms[i.min(3)], busy: i != 2, looks: false });
            let first = f.nodes.len();
            for j in 0..each {
                let main = j < 9.min(each / 3);
                let marks = [Mark::Sheet, Mark::Dot, Mark::Disc, Mark::Box, Mark::Dot, Mark::Gem];
                f.nodes.push(NodeIn {
                    id: format!("{i}-{j}"),
                    isle: i + 1,
                    name: if main { format!("part-{j}.mjs") } else { String::new() },
                    shown: true,
                    proven: j % 4 > 0,
                    main,
                    rank: 5,
                    ties: if main { vec![] } else { vec![first + j % 9.min(each / 3), first + j * 7 % j] },
                    mark: if main { Mark::Sheet } else { marks[j % 6] },
                    ink: Ink::of(forms[i.min(3)]),
                    ..Default::default()
                });
            }
        }
        let mut w = World::default();
        w.resize(size.0 as f32, size.1 as f32);
        w.feed(&f);
        if by > 1.0 {
            w.zoom(by, None);
        }
        let mut p = Painter::default();
        let mut out = vec![0; size.0 * size.1 * 4];
        let (mut step, mut draw) = (vec![], vec![]);
        for n in 0..120 {
            if n % 40 == 5 {
                w.pulse(&Pulse::Took { isle: 1, about: Some(0), with: vec![1, 2] });
            }
            let t = Instant::now();
            w.step(16.7);
            step.push(t.elapsed().as_secs_f64() * 1000.0);
            let t = Instant::now();
            p.draw(&w, &mut out, (size.0 as u32, size.1 as u32), 1.0, true);
            draw.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        let t = Instant::now();
        let l = names::lay(&w, 1.0, &[]);
        let lay = t.elapsed().as_secs_f64() * 1000.0;
        let mid = |l: &mut Vec<f64>| {
            l.sort_by(f64::total_cmp);
            (l[l.len() / 2], l[l.len() * 95 / 100])
        };
        let (s, d) = (mid(&mut step), mid(&mut draw));
        println!(
            "{members} members {all} things {size:?} x{by}: step {:.1}/{:.1} ms, draw {:.1}/{:.1} ms, names {} in {lay:.1} ms, drawn {}",
            s.0,
            s.1,
            d.0,
            d.1,
            l.len(),
            w.nodes.iter().filter(|n| w.drawn(n)).count()
        );
        if let Some(d) = &dir {
            let mut m = resvg::tiny_skia::Pixmap::new(size.0 as u32, size.1 as u32).unwrap();
            m.data_mut().copy_from_slice(&out);
            let t = resvg::tiny_skia::Transform::identity();
            let _ = (t, save(&m, &format!("{d}/pace-{members}-{all}-{by}.bmp")));
        }
    }
}
/// The simplest picture file there is.
fn save(m: &resvg::tiny_skia::Pixmap, to: &str) -> std::io::Result<()> {
    let (w, h) = (m.width(), m.height());
    let mut b = b"BM".to_vec();
    b.extend((54 + w * h * 4).to_le_bytes());
    b.extend([0; 4]);
    for x in [54, 40, w, 0u32.wrapping_sub(h), 1 | 32 << 16, 0, w * h * 4, 0, 0, 0, 0] {
        b.extend(x.to_le_bytes());
    }
    b.extend(m.data().chunks(4).flat_map(|p| [p[2], p[1], p[0], 255]));
    std::fs::write(to, b)
}
