use crate::fx;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Arc};

pub const PROPS: [(&str, f32, f32, f32); 8] = [("X",-1000.,1000.,0.),("Y",-700.,700.,0.),("Z",-1000.,3000.,0.),
    ("Rot X",-360.,360.,0.),("Rot Y",-360.,360.,0.),("Rot Z",-360.,360.,0.),("Scale",0.05,5.,1.),("Opacity",0.,1.,1.)];

#[derive(Clone)]
pub struct Img { pub w: usize, pub h: usize, pub px: Vec<u8> }
pub type Images = HashMap<String, Arc<Img>>;

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub enum Kind { Solid([u8; 3]), Image(String), Null, Adjust }

#[derive(Clone, Serialize, Deserialize)]
pub struct Layer {
    pub id: u32, pub name: String, pub kind: Kind, pub parent: Option<u32>,
    pub base: [f32; 8], pub keys: [Vec<(f32, f32)>; 8],
    pub fx: Vec<(usize, f32)>, pub start: f32, pub end: f32,
}

impl Layer {
    pub fn new(id: u32, name: String, kind: Kind) -> Self {
        Layer { id, name, kind, parent: None, base: PROPS.map(|p| p.3), keys: Default::default(), fx: vec![], start: 0., end: 10. }
    }
    pub fn value(&self, p: usize, t: f32) -> f32 {
        let k = &self.keys[p];
        let Some(first) = k.first() else { return self.base[p] };
        if t <= first.0 { return first.1 }
        for w in k.windows(2) {
            if t <= w[1].0 {
                let u = (t - w[0].0) / (w[1].0 - w[0].0);
                return w[0].1 + (w[1].1 - w[0].1) * u * u * (3. - 2. * u);
            }
        }
        k[k.len() - 1].1
    }
    pub fn key(&mut self, p: usize, t: f32, v: f32) {
        self.keys[p].retain(|k| (k.0 - t).abs() > 0.02);
        self.keys[p].push((t, v));
        self.keys[p].sort_by(|a, b| a.0.total_cmp(&b.0));
    }
}

fn world(all: &[Layer], l: &Layer, mut p: [f32; 3], t: f32) -> [f32; 3] {
    let mut cur = Some(l);
    for _ in 0..8 {
        let Some(l) = cur else { break };
        let s = l.value(6, t);
        p = p.map(|v| v * s);
        for (axis, a, b) in [(3, 1, 2), (4, 2, 0), (5, 0, 1)] {
            let (sn, cs) = l.value(axis, t).to_radians().sin_cos();
            (p[a], p[b]) = (p[a] * cs - p[b] * sn, p[a] * sn + p[b] * cs);
        }
        for i in 0..3 { p[i] += l.value(i, t) }
        cur = l.parent.and_then(|id| all.iter().find(|x| x.id == id));
    }
    p
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { [a[0]-b[0], a[1]-b[1], a[2]-b[2]] }
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 { a[0]*b[0] + a[1]*b[1] + a[2]*b[2] }
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]] }

fn draw(out: &mut Img, all: &[Layer], l: &Layer, images: &Images, t: f32) {
    let (mut src, dw, dh) = match &l.kind {
        Kind::Solid(c) => (Img { w: 256, h: 256, px: [c[0], c[1], c[2], 255].repeat(65536) }, 400., 400.),
        Kind::Image(path) => {
            let Some(i) = images.get(path) else { return };
            let k = (1280. / i.w as f32).min(720. / i.h as f32);
            ((**i).clone(), i.w as f32 * k, i.h as f32 * k)
        }
        _ => return,
    };
    for &(id, a) in &l.fx { fx::apply(id, a, t, &mut src) }
    let p0 = world(all, l, [-dw/2., -dh/2., 0.], t);
    let u = sub(world(all, l, [dw/2., -dh/2., 0.], t), p0);
    let v = sub(world(all, l, [-dw/2., dh/2., 0.], t), p0);
    let n = cross(u, v);
    let nn = dot(n, n);
    if nn < 1e-3 { return }
    const F: f32 = 1500.;
    let o = [0., 0., -F];
    let k = out.w as f32 / 1280.;
    let op = l.value(7, t).clamp(0., 1.);
    for y in 0..out.h {
        for x in 0..out.w {
            let d = [(x as f32 + 0.5) / k - 640., (y as f32 + 0.5) / k - 360., F];
            let den = dot(d, n);
            if den.abs() < 1e-6 { continue }
            let s = dot(sub(p0, o), n) / den;
            if s <= 0. { continue }
            let h = sub([o[0] + s*d[0], o[1] + s*d[1], o[2] + s*d[2]], p0);
            let a = dot(cross(h, v), n) / nn;
            let b = dot(cross(u, h), n) / nn;
            if !(0. ..1.).contains(&a) || !(0. ..1.).contains(&b) { continue }
            let si = ((b * src.h as f32) as usize * src.w + (a * src.w as f32) as usize) * 4;
            let di = (y * out.w + x) * 4;
            let al = src.px[si + 3] as f32 / 255. * op;
            for c in 0..3 {
                out.px[di+c] = (src.px[si+c] as f32 * al + out.px[di+c] as f32 * (1. - al)) as u8;
            }
        }
    }
}

pub fn render(all: &[Layer], images: &Images, t: f32, w: usize, h: usize) -> Img {
    let mut out = Img { w, h, px: [0, 0, 0, 255].repeat(w * h) };
    let mut group: Vec<&Layer> = vec![];
    for l in all.iter().map(Some).chain([None]) {
        if let Some(l) = l {
            if t < l.start || t > l.end { continue }
            if l.kind != Kind::Adjust { group.push(l); continue }
        }
        group.sort_by(|a, b| world(all, b, [0.; 3], t)[2].total_cmp(&world(all, a, [0.; 3], t)[2]));
        for g in group.drain(..) { draw(&mut out, all, g, images, t) }
        if let Some(adj) = l { for &(id, a) in &adj.fx { fx::apply(id, a, t, &mut out) } }
    }
    out
}
