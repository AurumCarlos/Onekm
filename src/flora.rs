//! What grows here: one table per kingdom, read by the generator and turned into shader
//! constants, so that both sides always agree.

/// How a woody species is built and where it lives. Lengths in metres.
pub struct Wood {
    pub name: &'static str,
    pub latin: &'static str,
    pub kind: Kind,
    /// Height at maturity, crown radius among neighbours.
    pub height: f32,
    pub crown: f32,
    /// Bare share of the trunk among neighbours, height of the widest point in the crown.
    pub base: f32,
    pub belly: f32,
    /// Share of the height reached by a single leading stem.
    pub apical: f32,
    pub wiggle: f32,
    pub droop: f32,
    /// Leaf length and width / length.
    pub leaf: f32,
    pub aspect: f32,
    /// Outline in `leafshape.wgsl`.
    pub outline: u32,
    /// Square metres of leaf over one of ground.
    pub lai: f32,
    /// Leaves in pairs along the shoot instead of alternate.
    pub paired: bool,
    pub green: [f32; 3],
    /// Two autumn tints, and the share of leaves turned in early October.
    pub gold: [f32; 3],
    pub rust: [f32; 3],
    pub turned: f32,
    /// Bark: 0 smooth, 1 papery birch, 2 lattice of ridges, 3 scales, 4 fine strips.
    pub bark: u32,
    pub bark_col: [f32; 3],
    /// Ecology: tolerance of shade 0..1, growth m/year, life span in years.
    pub shade: f32,
    pub speed: f32,
    pub life: f32,
    /// Limestone wanted (-1 acid only, 0 indifferent, 1 lime only), moisture and warmth optima.
    pub lime: f32,
    pub wet: f32,
    pub warm: f32,
    /// How narrow the moisture niche is.
    pub narrow: f32,
    /// Share of the seed rain.
    pub seeds: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Tree,
    Conifer,
    Shrub,
}

pub const CHESTNUT: usize = 0;
pub const OAK: usize = 1;
pub const DOWNY_OAK: usize = 2;
pub const BEECH: usize = 3;
pub const BIRCH: usize = 4;
pub const ALDER: usize = 5;
pub const ASH: usize = 6;
pub const WILLOW: usize = 7;
pub const MAPLE: usize = 8;
pub const CHERRY: usize = 9;
pub const HAZEL: usize = 10;
#[allow(dead_code)]
pub const HOLLY: usize = 11;
pub const BOX: usize = 12;
pub const JUNIPER: usize = 13;
pub const BLACKTHORN: usize = 14;
pub const HAWTHORN: usize = 15;
pub const PINE: usize = 16;
pub const DOUGLAS: usize = 17;
pub const APPLE: usize = 18;
pub const WALNUT: usize = 19;
pub const ELDER: usize = 20;
/// Not a tree: the climber that some trees carry. Never sown by itself.
pub const IVY: usize = 21;

const fn w(name: &'static str, latin: &'static str, kind: Kind) -> Wood {
    Wood {
        name,
        latin,
        kind,
        height: 16.0,
        crown: 3.6,
        base: 0.40,
        belly: 0.45,
        apical: 0.6,
        wiggle: 0.16,
        droop: 0.0,
        leaf: 0.09,
        aspect: 0.6,
        outline: 9,
        lai: 4.0,
        paired: false,
        green: [0.055, 0.095, 0.020],
        gold: [0.42, 0.29, 0.035],
        rust: [0.23, 0.115, 0.035],
        turned: 0.25,
        bark: 2,
        bark_col: [0.17, 0.145, 0.115],
        shade: 0.5,
        speed: 0.4,
        life: 180.0,
        lime: 0.0,
        wet: 0.45,
        warm: 0.5,
        narrow: 1.0,
        seeds: 1.0,
    }
}

#[rustfmt::skip]
pub const WOODS: [Wood; 22] = [
    Wood { height: 18.0, crown: 6.4, base: 0.28, apical: 0.36, wiggle: 0.24, leaf: 0.175, aspect: 0.36, outline: 10, lai: 4.2, green: [0.070, 0.105, 0.018], gold: [0.46, 0.31, 0.040], rust: [0.27, 0.135, 0.038], turned: 0.40, bark_col: [0.150, 0.128, 0.104], shade: 0.45, speed: 0.55, life: 400.0, lime: -0.9, wet: 0.42, warm: 0.55, seeds: 2.0, ..w("Sweet chestnut", "Castanea sativa", Kind::Tree) },
    Wood { height: 19.0, crown: 6.6, base: 0.32, belly: 0.5, apical: 0.36, wiggle: 0.30, leaf: 0.105, aspect: 0.62, outline: 1, lai: 3.8, green: [0.050, 0.082, 0.018], gold: [0.33, 0.235, 0.045], rust: [0.235, 0.130, 0.045], turned: 0.16, bark_col: [0.142, 0.125, 0.104], shade: 0.30, speed: 0.36, life: 450.0, lime: -0.3, wet: 0.48, warm: 0.50, seeds: 1.5, ..w("Pedunculate oak", "Quercus robur", Kind::Tree) },
    Wood { height: 9.5, crown: 3.9, base: 0.22, belly: 0.5, apical: 0.30, wiggle: 0.36, leaf: 0.075, aspect: 0.62, outline: 17, lai: 3.0, green: [0.062, 0.084, 0.028], gold: [0.31, 0.215, 0.050], rust: [0.215, 0.125, 0.050], turned: 0.14, bark_col: [0.120, 0.111, 0.098], shade: 0.20, speed: 0.20, life: 350.0, lime: 0.9, wet: 0.18, warm: 0.75, seeds: 1.5, ..w("Downy oak", "Quercus pubescens", Kind::Tree) },
    Wood { height: 22.0, crown: 6.0, base: 0.36, belly: 0.42, apical: 0.56, wiggle: 0.16, leaf: 0.082, aspect: 0.62, outline: 0, lai: 5.6, green: [0.050, 0.088, 0.016], gold: [0.47, 0.27, 0.035], rust: [0.30, 0.125, 0.030], turned: 0.22, bark: 0, bark_col: [0.192, 0.186, 0.166], shade: 0.82, speed: 0.38, life: 300.0, lime: -0.1, wet: 0.52, warm: 0.15, seeds: 0.45, ..w("Beech", "Fagus sylvatica", Kind::Tree) },
    Wood { height: 16.0, crown: 2.8, base: 0.42, belly: 0.38, apical: 0.90, wiggle: 0.13, droop: 0.11, leaf: 0.055, aspect: 0.80, outline: 2, lai: 2.6, green: [0.085, 0.120, 0.020], gold: [0.56, 0.41, 0.035], rust: [0.38, 0.23, 0.040], turned: 0.55, bark: 1, bark_col: [0.40, 0.385, 0.35], shade: 0.05, speed: 0.65, life: 80.0, lime: -0.6, wet: 0.45, warm: 0.40, seeds: 0.55, ..w("Silver birch", "Betula pendula", Kind::Tree) },
    Wood { height: 15.0, crown: 3.4, base: 0.26, belly: 0.42, apical: 0.85, wiggle: 0.12, leaf: 0.078, aspect: 0.90, outline: 3, lai: 4.2, green: [0.036, 0.068, 0.016], gold: [0.13, 0.12, 0.030], rust: [0.12, 0.085, 0.035], turned: 0.05, bark: 3, bark_col: [0.150, 0.130, 0.105], shade: 0.35, speed: 0.55, life: 90.0, lime: 0.0, wet: 1.0, warm: 0.45, narrow: 3.6, seeds: 2.0, ..w("Alder", "Alnus glutinosa", Kind::Tree) },
    Wood { height: 21.0, crown: 4.8, base: 0.36, belly: 0.5, apical: 0.66, wiggle: 0.12, leaf: 0.085, aspect: 0.32, outline: 14, lai: 3.2, paired: true, green: [0.066, 0.100, 0.026], gold: [0.40, 0.36, 0.060], rust: [0.24, 0.20, 0.060], turned: 0.30, bark_col: [0.178, 0.168, 0.143], shade: 0.45, speed: 0.55, life: 180.0, lime: 0.3, wet: 0.82, warm: 0.45, narrow: 2.4, seeds: 1.4, ..w("Ash", "Fraxinus excelsior", Kind::Tree) },
    Wood { height: 11.0, crown: 4.4, base: 0.16, belly: 0.55, apical: 0.35, wiggle: 0.22, droop: 0.05, leaf: 0.095, aspect: 0.18, outline: 4, lai: 3.4, green: [0.095, 0.125, 0.060], gold: [0.40, 0.36, 0.070], rust: [0.25, 0.20, 0.070], turned: 0.18, bark_col: [0.175, 0.160, 0.130], shade: 0.10, speed: 0.75, life: 70.0, lime: 0.1, wet: 1.0, warm: 0.5, narrow: 3.8, seeds: 1.2, ..w("White willow", "Salix alba", Kind::Tree) },
    Wood { height: 7.0, crown: 3.0, base: 0.20, belly: 0.5, apical: 0.30, wiggle: 0.24, leaf: 0.050, aspect: 1.05, outline: 13, lai: 3.6, paired: true, green: [0.060, 0.090, 0.020], gold: [0.54, 0.27, 0.030], rust: [0.35, 0.105, 0.032], turned: 0.50, bark: 4, bark_col: [0.175, 0.155, 0.130], shade: 0.35, speed: 0.20, life: 150.0, lime: 1.0, wet: 0.18, warm: 0.85, seeds: 1.2, ..w("Montpellier maple", "Acer monspessulanum", Kind::Tree) },
    Wood { height: 16.0, crown: 3.9, base: 0.40, apical: 0.66, wiggle: 0.10, leaf: 0.105, aspect: 0.48, outline: 5, lai: 3.0, green: [0.070, 0.100, 0.022], gold: [0.52, 0.27, 0.035], rust: [0.32, 0.085, 0.032], turned: 0.48, bark: 0, bark_col: [0.185, 0.130, 0.105], shade: 0.30, speed: 0.55, life: 90.0, lime: 0.2, wet: 0.50, warm: 0.5, seeds: 0.35, ..w("Wild cherry", "Prunus avium", Kind::Tree) },
    Wood { height: 4.8, crown: 2.4, base: 0.16, belly: 0.66, apical: 0.0, wiggle: 0.17, leaf: 0.074, aspect: 0.82, outline: 8, lai: 2.5, green: [0.066, 0.108, 0.022], gold: [0.44, 0.36, 0.045], rust: [0.26, 0.18, 0.045], turned: 0.30, bark: 0, bark_col: [0.158, 0.143, 0.120], shade: 0.75, speed: 0.45, life: 60.0, lime: 0.1, wet: 0.55, warm: 0.45, seeds: 1.4, ..w("Hazel", "Corylus avellana", Kind::Shrub) },
    Wood { height: 5.5, crown: 1.8, base: 0.05, belly: 0.35, apical: 0.80, wiggle: 0.14, leaf: 0.060, aspect: 0.58, outline: 11, lai: 2.1, green: [0.018, 0.045, 0.014], gold: [0.024, 0.056, 0.018], rust: [0.10, 0.075, 0.030], turned: 0.02, bark: 0, bark_col: [0.225, 0.220, 0.195], shade: 1.0, speed: 0.16, life: 200.0, lime: -0.4, wet: 0.52, warm: 0.40, seeds: 0.3, ..w("Holly", "Ilex aquifolium", Kind::Shrub) },
    Wood { height: 2.6, crown: 1.1, base: 0.03, belly: 0.5, apical: 0.30, wiggle: 0.24, leaf: 0.019, aspect: 0.52, outline: 12, lai: 3.8, paired: true, green: [0.030, 0.060, 0.014], gold: [0.17, 0.105, 0.030], rust: [0.26, 0.105, 0.030], turned: 0.12, bark: 3, bark_col: [0.245, 0.225, 0.175], shade: 0.95, speed: 0.07, life: 300.0, lime: 1.0, wet: 0.22, warm: 0.65, seeds: 2.6, ..w("Box", "Buxus sempervirens", Kind::Shrub) },
    Wood { height: 2.7, crown: 0.75, base: 0.02, belly: 0.35, apical: 0.60, wiggle: 0.14, leaf: 0.016, aspect: 0.10, outline: 6, lai: 5.0, green: [0.082, 0.116, 0.070], gold: [0.090, 0.112, 0.060], rust: [0.18, 0.10, 0.04], turned: 0.03, bark: 4, bark_col: [0.180, 0.115, 0.080], shade: 0.05, speed: 0.10, life: 120.0, lime: 0.7, wet: 0.12, warm: 0.75, seeds: 1.8, ..w("Juniper", "Juniperus communis", Kind::Shrub) },
    Wood { height: 2.4, crown: 1.2, base: 0.06, belly: 0.6, apical: 0.0, wiggle: 0.34, leaf: 0.034, aspect: 0.48, outline: 5, lai: 3.0, green: [0.050, 0.075, 0.022], gold: [0.36, 0.26, 0.045], rust: [0.25, 0.12, 0.045], turned: 0.35, bark: 0, bark_col: [0.080, 0.065, 0.055], shade: 0.10, speed: 0.20, life: 45.0, lime: 0.5, wet: 0.35, warm: 0.65, seeds: 1.6, ..w("Blackthorn", "Prunus spinosa", Kind::Shrub) },
    Wood { height: 4.6, crown: 1.7, base: 0.12, belly: 0.55, apical: 0.20, wiggle: 0.30, leaf: 0.040, aspect: 0.85, outline: 15, lai: 3.6, green: [0.056, 0.086, 0.024], gold: [0.40, 0.25, 0.040], rust: [0.33, 0.095, 0.035], turned: 0.38, bark: 3, bark_col: [0.190, 0.160, 0.125], shade: 0.30, speed: 0.22, life: 120.0, lime: 0.4, wet: 0.42, warm: 0.55, seeds: 1.1, ..w("Hawthorn", "Crataegus monogyna", Kind::Shrub) },
    Wood { height: 18.0, crown: 3.7, base: 0.50, belly: 0.5, apical: 0.95, wiggle: 0.12, leaf: 0.055, aspect: 0.03, outline: 6, lai: 2.8, green: [0.040, 0.068, 0.036], gold: [0.20, 0.13, 0.040], rust: [0.24, 0.13, 0.045], turned: 0.10, bark: 3, bark_col: [0.175, 0.128, 0.094], shade: 0.08, speed: 0.42, life: 200.0, lime: -0.1, wet: 0.25, warm: 0.60, seeds: 0.45, ..w("Scots pine", "Pinus sylvestris", Kind::Conifer) },
    Wood { height: 30.0, crown: 3.7, base: 0.45, belly: 0.2, apical: 1.0, wiggle: 0.03, leaf: 0.026, aspect: 0.06, outline: 6, lai: 5.5, green: [0.022, 0.050, 0.019], gold: [0.03, 0.055, 0.02], rust: [0.16, 0.09, 0.035], turned: 0.02, bark: 2, bark_col: [0.160, 0.125, 0.095], shade: 0.65, speed: 0.75, life: 300.0, lime: -0.6, wet: 0.55, warm: 0.35, seeds: 0.0, ..w("Douglas fir", "Pseudotsuga menziesii", Kind::Conifer) },
    Wood { height: 5.2, crown: 2.5, base: 0.28, belly: 0.5, apical: 0.10, wiggle: 0.30, leaf: 0.075, aspect: 0.60, outline: 5, lai: 3.0, green: [0.060, 0.092, 0.028], gold: [0.34, 0.27, 0.050], rust: [0.22, 0.125, 0.045], turned: 0.25, bark: 3, bark_col: [0.190, 0.170, 0.140], shade: 0.10, speed: 0.25, life: 90.0, seeds: 0.02, ..w("Apple", "Malus domestica", Kind::Tree) },
    Wood { height: 13.0, crown: 5.6, base: 0.22, belly: 0.5, apical: 0.25, wiggle: 0.20, leaf: 0.115, aspect: 0.48, outline: 14, lai: 3.4, paired: true, green: [0.066, 0.095, 0.024], gold: [0.44, 0.32, 0.045], rust: [0.20, 0.125, 0.045], turned: 0.45, bark_col: [0.260, 0.245, 0.215], shade: 0.10, speed: 0.40, life: 160.0, lime: 0.5, wet: 0.45, warm: 0.60, seeds: 0.03, ..w("Walnut", "Juglans regia", Kind::Tree) },
    Wood { height: 4.0, crown: 1.7, base: 0.08, belly: 0.6, apical: 0.0, wiggle: 0.22, leaf: 0.095, aspect: 0.46, outline: 14, lai: 3.0, paired: true, green: [0.062, 0.095, 0.030], gold: [0.36, 0.32, 0.080], rust: [0.24, 0.17, 0.060], turned: 0.35, bark: 4, bark_col: [0.255, 0.230, 0.185], shade: 0.40, speed: 0.45, life: 35.0, lime: 0.2, wet: 0.68, warm: 0.5, seeds: 0.35, ..w("Elder", "Sambucus nigra", Kind::Shrub) },
    Wood { height: 1.0, crown: 0.5, leaf: 0.058, aspect: 0.95, outline: 16, green: [0.024, 0.052, 0.014], gold: [0.075, 0.095, 0.022], rust: [0.15, 0.10, 0.035], turned: 0.05, seeds: 0.0, ..w("Ivy", "Hedera helix", Kind::Shrub) },
];

impl Wood {
    /// Length of a leafy shoot.
    pub fn shoot(&self) -> f32 {
        if self.kind == Kind::Conifer {
            // Short needles want short shoots, or the twig shows more than its green.
            (self.leaf * 4.6).clamp(0.064, 0.15)
        } else {
            (self.leaf * if self.paired { 2.0 } else { 2.5 }).clamp(0.05, 0.40)
        }
    }
}

/// The tables as WGSL constants, put in front of every shader.
pub fn wgsl() -> String {
    let v3 = |c: [f32; 3]| format!("vec3f({:?}, {:?}, {:?})", c[0], c[1], c[2]);
    let n = WOODS.len();
    let list = |name: &str, ty: &str, f: &dyn Fn(&Wood) -> String| {
        let v: Vec<String> = WOODS.iter().map(f).collect();
        format!("const {name} = array<{ty}, {n}>({});\n", v.join(", "))
    };
    let mut s = format!("const WOODS = {n}u;\n");
    s += &list("W_GREEN", "vec3f", &|w| v3(w.green));
    s += &list("W_GOLD", "vec3f", &|w| v3(w.gold));
    s += &list("W_RUST", "vec3f", &|w| v3(w.rust));
    s += &list("W_BARK", "vec4f", &|w| {
        format!("vec4f({:?}, {:?}, {:?}, {:?})", w.bark_col[0], w.bark_col[1], w.bark_col[2], w.bark as f32)
    });
    // Leaf length, aspect, outline, 1 when paired.
    s += &list("W_LEAF", "vec4f", &|w| {
        format!("vec4f({:?}, {:?}, {:?}, {:?})", w.leaf, w.aspect, w.outline as f32, w.paired as u8 as f32)
    });
    s += &list("W_SHOOT", "f32", &|w| format!("{:?}", w.shoot()));
    // Share turned, droop, belly, conifer.
    s += &list("W_LOOK", "vec4f", &|w| {
        let c = (w.kind == Kind::Conifer) as u8 as f32;
        format!("vec4f({:?}, {:?}, {:?}, {:?})", w.turned, w.droop, w.belly, c)
    });
    s
}
