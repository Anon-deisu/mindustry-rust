// Source: core/src/mindustry/graphics/Voronoi.java
use crate::arc::math::Vec2;
use std::cmp::Ordering;

const LE: usize = 0;
const RE: usize = 1;

#[derive(Clone, Copy, Debug)]
pub struct GraphEdge {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
    pub site1: i32,
    pub site2: i32,
}
struct Site {
    coord: Vec2,
    sitenbr: i32,
}
#[derive(Default)]
struct Halfedge {
    left: Option<usize>,
    right: Option<usize>,
    edge: Option<usize>,
    deleted: bool,
    pm: usize,
    vertex: Option<usize>,
    ystar: f32,
    pqnext: Option<usize>,
}
struct Edge {
    a: f32,
    b: f32,
    c: f32,
    ep: [Option<usize>; 2],
    reg: [usize; 2],
    _edgenbr: i32,
}

/// Fortune sweep with allocation indices retaining the original Site/Edge/Halfedge identity.
/// Deleted beach-line entries remain allocated while hash buckets may reference them.
pub struct Voronoi {
    siteidx: usize,
    sites: Vec<Site>,
    sorted_sites: Vec<usize>,
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
    ymin: f32,
    deltay: f32,
    nvertices: i32,
    bottomsite: usize,
    pqcount: usize,
    pqmin: usize,
    pqhash: Vec<usize>,
    elhash: Vec<Option<usize>>,
    halfedges: Vec<Halfedge>,
    edges: Vec<Edge>,
    all_edges: Vec<GraphEdge>,
}
impl Voronoi {
    pub fn generate(
        values: &[Vec2],
        mut min_x: f32,
        mut max_x: f32,
        mut min_y: f32,
        mut max_y: f32,
    ) -> Vec<GraphEdge> {
        let first = values[0];
        let (mut xmin, mut xmax, mut ymin, mut ymax) = (first.x, first.x, first.y, first.y);
        let mut sites = Vec::with_capacity(values.len());
        for (i, &coord) in values.iter().enumerate() {
            sites.push(Site {
                coord,
                sitenbr: i as i32,
            });
            if coord.x < xmin {
                xmin = coord.x;
            } else if coord.x > xmax {
                xmax = coord.x;
            }
            if coord.y < ymin {
                ymin = coord.y;
            } else if coord.y > ymax {
                ymax = coord.y;
            }
        }
        let mut sorted_sites: Vec<_> = (0..sites.len()).collect();
        sorted_sites.sort_by(|&a, &b| {
            let (a, b) = (sites[a].coord, sites[b].coord);
            if a.y < b.y {
                Ordering::Less
            } else if a.y > b.y {
                Ordering::Greater
            } else {
                java_float_compare(a.x, b.x)
            }
        });
        let rtsites = ((values.len() as f32 + 4.0) as f64).sqrt() as usize;
        if min_x > max_x {
            std::mem::swap(&mut min_x, &mut max_x);
        }
        if min_y > max_y {
            std::mem::swap(&mut min_y, &mut max_y);
        }
        let mut this = Self {
            siteidx: 0,
            sites,
            sorted_sites,
            min_x,
            max_x,
            min_y,
            max_y,
            ymin,
            deltay: ymax - ymin,
            nvertices: 0,
            bottomsite: 0,
            pqcount: 0,
            pqmin: 0,
            pqhash: Vec::new(),
            elhash: vec![None; 2 * rtsites],
            halfedges: Vec::new(),
            edges: Vec::new(),
            all_edges: Vec::new(),
        };
        for _ in 0..4 * rtsites {
            let h = this.new_he(None, LE);
            this.pqhash.push(h);
        }
        let leftend = this.new_he(None, LE);
        let rightend = this.new_he(None, LE);
        this.halfedges[leftend].right = Some(rightend);
        this.halfedges[rightend].left = Some(leftend);
        this.elhash[0] = Some(leftend);
        let last = this.elhash.len() - 1;
        this.elhash[last] = Some(rightend);
        this.bottomsite = this.next().unwrap();
        let mut newsite = this.next();
        let mut newintstar = None;
        let deltax = xmax - xmin;
        loop {
            if this.pqcount != 0 {
                while this.halfedges[this.pqhash[this.pqmin]].pqnext.is_none() {
                    this.pqmin += 1;
                }
                let h = &this.halfedges[this.halfedges[this.pqhash[this.pqmin]].pqnext.unwrap()];
                newintstar = Some(Vec2::new(this.sites[h.vertex.unwrap()].coord.x, h.ystar));
            }
            let site_event = newsite.is_some_and(|s| {
                let p = this.sites[s].coord;
                this.pqcount == 0
                    || p.y < newintstar.unwrap().y
                    || (p.y == newintstar.unwrap().y && p.x < newintstar.unwrap().x)
            });
            if site_event {
                let s = newsite.unwrap();
                let p = this.sites[s].coord;
                let mut bucket = ((p.x - xmin) / deltax * this.elhash.len() as f32) as i32;
                if bucket < 0 {
                    bucket = 0;
                }
                if bucket >= this.elhash.len() as i32 {
                    bucket = this.elhash.len() as i32 - 1;
                }
                let mut he = this.get_hash(bucket);
                if he.is_none() {
                    for i in 1..this.elhash.len() as i32 {
                        he = this.get_hash(bucket - i);
                        if he.is_some() {
                            break;
                        }
                        he = this.get_hash(bucket + i);
                        if he.is_some() {
                            break;
                        }
                    }
                }
                let mut he = he.unwrap();
                if he == leftend || (he != rightend && this.right(he, p)) {
                    loop {
                        he = this.halfedges[he].right.unwrap();
                        if he == rightend || !this.right(he, p) {
                            break;
                        }
                    }
                    he = this.halfedges[he].left.unwrap();
                } else {
                    loop {
                        he = this.halfedges[he].left.unwrap();
                        if he == leftend || this.right(he, p) {
                            break;
                        }
                    }
                }
                if bucket > 0 && bucket < this.elhash.len() as i32 - 1 {
                    this.elhash[bucket as usize] = Some(he);
                }
                let mut lbnd = he;
                let rbnd = this.halfedges[lbnd].right.unwrap();
                let bot = this.right_reg(lbnd);
                let e = this.bisect(bot, s);
                let mut bisector = this.new_he(Some(e), LE);
                this.insert(lbnd, bisector);
                if let Some(v) = this.intersect(lbnd, bisector) {
                    this.pqdelete(lbnd);
                    let offset = this.sites[v].coord.dst(this.sites[s].coord);
                    this.pqinsert(lbnd, v, offset);
                }
                lbnd = bisector;
                bisector = this.new_he(Some(e), RE);
                this.insert(lbnd, bisector);
                if let Some(v) = this.intersect(bisector, rbnd) {
                    let offset = this.sites[v].coord.dst(this.sites[s].coord);
                    this.pqinsert(bisector, v, offset);
                }
                newsite = this.next();
            } else if this.pqcount != 0 {
                let head = this.pqhash[this.pqmin];
                let lbnd = this.halfedges[head].pqnext.unwrap();
                this.halfedges[head].pqnext = this.halfedges[lbnd].pqnext;
                this.pqcount -= 1;
                let llbnd = this.halfedges[lbnd].left.unwrap();
                let rbnd = this.halfedges[lbnd].right.unwrap();
                let rrbnd = this.halfedges[rbnd].right.unwrap();
                let mut bot = this.left_reg(lbnd);
                let mut top = this.right_reg(rbnd);
                let v = this.halfedges[lbnd].vertex.unwrap();
                this.sites[v].sitenbr = this.nvertices;
                this.nvertices += 1;
                this.endpoint(
                    this.halfedges[lbnd].edge.unwrap(),
                    this.halfedges[lbnd].pm,
                    v,
                );
                this.endpoint(
                    this.halfedges[rbnd].edge.unwrap(),
                    this.halfedges[rbnd].pm,
                    v,
                );
                this.delete(lbnd);
                this.pqdelete(rbnd);
                this.delete(rbnd);
                let mut pm = LE;
                if this.sites[bot].coord.y > this.sites[top].coord.y {
                    std::mem::swap(&mut bot, &mut top);
                    pm = RE;
                }
                let e = this.bisect(bot, top);
                let bisector = this.new_he(Some(e), pm);
                this.insert(llbnd, bisector);
                this.endpoint(e, RE - pm, v);
                if let Some(p) = this.intersect(llbnd, bisector) {
                    this.pqdelete(llbnd);
                    let offset = this.sites[p].coord.dst(this.sites[bot].coord);
                    this.pqinsert(llbnd, p, offset);
                }
                if let Some(p) = this.intersect(bisector, rrbnd) {
                    let offset = this.sites[p].coord.dst(this.sites[bot].coord);
                    this.pqinsert(bisector, p, offset);
                }
            } else {
                break;
            }
        }
        let mut lbnd = this.halfedges[leftend].right.unwrap();
        while lbnd != rightend {
            this.clip_line(this.halfedges[lbnd].edge.unwrap());
            lbnd = this.halfedges[lbnd].right.unwrap();
        }
        this.all_edges
    }
    fn next(&mut self) -> Option<usize> {
        if self.siteidx < self.sorted_sites.len() {
            let s = self.sorted_sites[self.siteidx];
            self.siteidx += 1;
            Some(s)
        } else {
            None
        }
    }
    fn bisect(&mut self, s1: usize, s2: usize) -> usize {
        let p = self.sites[s1].coord;
        let q = self.sites[s2].coord;
        let dx = q.x - p.x;
        let dy = q.y - p.y;
        let adx = if dx > 0.0 { dx } else { -dx };
        let ady = if dy > 0.0 { dy } else { -dy };
        let mut c = p.x * dx + p.y * dy + (dx * dx + dy * dy) * 0.5;
        let (a, b) = if adx > ady {
            c /= dx;
            (1.0, dy / dx)
        } else {
            c /= dy;
            (dx / dy, 1.0)
        };
        let id = self.edges.len();
        self.edges.push(Edge {
            a,
            b,
            c,
            ep: [None, None],
            reg: [s1, s2],
            _edgenbr: id as i32,
        });
        id
    }
    fn new_he(&mut self, edge: Option<usize>, pm: usize) -> usize {
        let id = self.halfedges.len();
        self.halfedges.push(Halfedge {
            edge,
            pm,
            ..Halfedge::default()
        });
        id
    }
    fn pqbucket(&mut self, he: usize) -> usize {
        let mut bucket = ((self.halfedges[he].ystar - self.ymin) / self.deltay
            * self.pqhash.len() as f32) as i32;
        if bucket < 0 {
            bucket = 0;
        }
        if bucket >= self.pqhash.len() as i32 {
            bucket = self.pqhash.len() as i32 - 1;
        }
        let bucket = bucket as usize;
        if bucket < self.pqmin {
            self.pqmin = bucket;
        }
        bucket
    }
    fn pqinsert(&mut self, he: usize, v: usize, offset: f32) {
        self.halfedges[he].vertex = Some(v);
        self.halfedges[he].ystar = self.sites[v].coord.y + offset;
        let bucket = self.pqbucket(he);
        let mut last = self.pqhash[bucket];
        while let Some(next) = self.halfedges[last].pqnext {
            if !(self.halfedges[he].ystar > self.halfedges[next].ystar
                || (self.halfedges[he].ystar == self.halfedges[next].ystar
                    && self.sites[v].coord.x
                        > self.sites[self.halfedges[next].vertex.unwrap()].coord.x))
            {
                break;
            }
            last = next;
        }
        self.halfedges[he].pqnext = self.halfedges[last].pqnext;
        self.halfedges[last].pqnext = Some(he);
        self.pqcount += 1;
    }
    fn pqdelete(&mut self, he: usize) {
        if self.halfedges[he].vertex.is_some() {
            let bucket = self.pqbucket(he);
            let mut last = self.pqhash[bucket];
            while self.halfedges[last].pqnext != Some(he) {
                last = self.halfedges[last].pqnext.unwrap();
            }
            self.halfedges[last].pqnext = self.halfedges[he].pqnext;
            self.pqcount -= 1;
            self.halfedges[he].vertex = None;
        }
    }
    fn left_reg(&self, he: usize) -> usize {
        let h = &self.halfedges[he];
        match h.edge {
            None => self.bottomsite,
            Some(e) => self.edges[e].reg[h.pm],
        }
    }
    fn right_reg(&self, he: usize) -> usize {
        let h = &self.halfedges[he];
        match h.edge {
            None => self.bottomsite,
            Some(e) => self.edges[e].reg[RE - h.pm],
        }
    }
    fn insert(&mut self, lb: usize, new: usize) {
        let right = self.halfedges[lb].right.unwrap();
        self.halfedges[new].left = Some(lb);
        self.halfedges[new].right = Some(right);
        self.halfedges[right].left = Some(new);
        self.halfedges[lb].right = Some(new);
    }
    fn delete(&mut self, he: usize) {
        let left = self.halfedges[he].left.unwrap();
        let right = self.halfedges[he].right.unwrap();
        self.halfedges[left].right = Some(right);
        self.halfedges[right].left = Some(left);
        self.halfedges[he].deleted = true;
    }
    fn get_hash(&mut self, b: i32) -> Option<usize> {
        if b < 0 || b >= self.elhash.len() as i32 {
            return None;
        }
        let h = self.elhash[b as usize];
        if h.is_none() || !self.halfedges[h.unwrap()].deleted {
            return h;
        }
        self.elhash[b as usize] = None;
        None
    }
    fn endpoint(&mut self, e: usize, lr: usize, s: usize) {
        self.edges[e].ep[lr] = Some(s);
        if self.edges[e].ep[RE - lr].is_none() {
            return;
        }
        self.clip_line(e);
    }
    fn clip_line(&mut self, id: usize) {
        let e = &self.edges[id];
        let p = self.sites[e.reg[0]].coord;
        let q = self.sites[e.reg[1]].coord;
        if (((q.x - p.x) * (q.x - p.x) + (q.y - p.y) * (q.y - p.y)) as f64).sqrt() < 1.0 {
            return;
        }
        let (s1, s2) = if e.a == 1.0 && e.b >= 0.0 {
            (e.ep[1], e.ep[0])
        } else {
            (e.ep[0], e.ep[1])
        };
        let (mut x1, mut x2, mut y1, mut y2);
        if e.a == 1.0 {
            y1 = self.min_y;
            if let Some(s) = s1 {
                if self.sites[s].coord.y > self.min_y {
                    y1 = self.sites[s].coord.y;
                }
            }
            if y1 > self.max_y {
                y1 = self.max_y;
            }
            x1 = e.c - e.b * y1;
            y2 = self.max_y;
            if let Some(s) = s2 {
                if self.sites[s].coord.y < self.max_y {
                    y2 = self.sites[s].coord.y;
                }
            }
            if y2 < self.min_y {
                y2 = self.min_y;
            }
            x2 = e.c - e.b * y2;
            if ((x1 > self.max_x) & (x2 > self.max_x)) | ((x1 < self.min_x) & (x2 < self.min_x)) {
                return;
            }
            if x1 > self.max_x {
                x1 = self.max_x;
                y1 = (e.c - x1) / e.b;
            }
            if x1 < self.min_x {
                x1 = self.min_x;
                y1 = (e.c - x1) / e.b;
            }
            if x2 > self.max_x {
                x2 = self.max_x;
                y2 = (e.c - x2) / e.b;
            }
            if x2 < self.min_x {
                x2 = self.min_x;
                y2 = (e.c - x2) / e.b;
            }
        } else {
            x1 = self.min_x;
            if let Some(s) = s1 {
                if self.sites[s].coord.x > self.min_x {
                    x1 = self.sites[s].coord.x;
                }
            }
            if x1 > self.max_x {
                x1 = self.max_x;
            }
            y1 = e.c - e.a * x1;
            x2 = self.max_x;
            if let Some(s) = s2 {
                if self.sites[s].coord.x < self.max_x {
                    x2 = self.sites[s].coord.x;
                }
            }
            if x2 < self.min_x {
                x2 = self.min_x;
            }
            y2 = e.c - e.a * x2;
            if ((y1 > self.max_y) & (y2 > self.max_y)) | ((y1 < self.min_y) & (y2 < self.min_y)) {
                return;
            }
            if y1 > self.max_y {
                y1 = self.max_y;
                x1 = (e.c - y1) / e.a;
            }
            if y1 < self.min_y {
                y1 = self.min_y;
                x1 = (e.c - y1) / e.a;
            }
            if y2 > self.max_y {
                y2 = self.max_y;
                x2 = (e.c - y2) / e.a;
            }
            if y2 < self.min_y {
                y2 = self.min_y;
                x2 = (e.c - y2) / e.a;
            }
        }
        self.all_edges.push(GraphEdge {
            x1,
            y1,
            x2,
            y2,
            site1: self.sites[e.reg[0]].sitenbr,
            site2: self.sites[e.reg[1]].sitenbr,
        });
    }
    fn right(&self, el: usize, p: Vec2) -> bool {
        let h = &self.halfedges[el];
        let e = &self.edges[h.edge.unwrap()];
        let top = self.sites[e.reg[1]].coord;
        let right_of = p.x > top.x;
        if right_of && h.pm == LE {
            return true;
        }
        if !right_of && h.pm == RE {
            return false;
        }
        let mut above;
        if e.a == 1.0 {
            let dyp = p.y - top.y;
            let dxp = p.x - top.x;
            let mut fast = false;
            if ((!right_of) & (e.b < 0.0)) | (right_of & (e.b >= 0.0)) {
                above = dyp >= e.b * dxp;
                fast = above;
            } else {
                above = p.x + p.y * e.b > e.c;
                if e.b < 0.0 {
                    above = !above;
                }
                if !above {
                    fast = true;
                }
            }
            if !fast {
                let dxs = top.x - self.sites[e.reg[0]].coord.x;
                // Java's unsuffixed 1.0/2.0 promote only the parenthesized factor to double.
                above = ((e.b * (dxp * dxp - dyp * dyp)) as f64)
                    < (dxs * dyp) as f64
                        * (1.0 + 2.0 * dxp as f64 / dxs as f64 + (e.b * e.b) as f64);
                if e.b < 0.0 {
                    above = !above;
                }
            }
        } else {
            let yl = e.c - e.a * p.x;
            let t1 = p.y - yl;
            let t2 = p.x - top.x;
            let t3 = yl - top.y;
            above = t1 * t1 > t2 * t2 + t3 * t3;
        }
        (h.pm == LE) == above
    }
    fn intersect(&mut self, el1: usize, el2: usize) -> Option<usize> {
        let e1 = &self.edges[self.halfedges[el1].edge?];
        let e2 = &self.edges[self.halfedges[el2].edge?];
        if e1.reg[1] == e2.reg[1] {
            return None;
        }
        let d = e1.a * e2.b - e1.b * e2.a;
        if -1.0e-10_f64 < d as f64 && (d as f64) < 1.0e-10_f64 {
            return None;
        }
        let xint = (e1.c * e2.b - e2.c * e1.b) / d;
        let yint = (e2.c * e1.a - e1.c * e2.a) / d;
        let p = self.sites[e1.reg[1]].coord;
        let q = self.sites[e2.reg[1]].coord;
        let (el, e) = if p.y < q.y || (p.y == q.y && p.x < q.x) {
            (el1, e1)
        } else {
            (el2, e2)
        };
        let right_of = xint >= self.sites[e.reg[1]].coord.x;
        if (right_of && self.halfedges[el].pm == LE) || (!right_of && self.halfedges[el].pm == RE) {
            return None;
        }
        let id = self.sites.len();
        self.sites.push(Site {
            coord: Vec2::new(xint, yint),
            sitenbr: 0,
        });
        Some(id)
    }
}
fn java_float_compare(a: f32, b: f32) -> Ordering {
    if a < b {
        return Ordering::Less;
    }
    if a > b {
        return Ordering::Greater;
    }
    let bits = |v: f32| {
        if v.is_nan() {
            0x7fc00000_i32
        } else {
            v.to_bits() as i32
        }
    };
    bits(a).cmp(&bits(b))
}
