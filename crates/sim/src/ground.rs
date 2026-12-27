use dotorama_scene::{Terrain, WATER_DROP};
use glam::Vec2;

/// 걸어 올라갈 수 있는 최대 높이 차이
pub const STEP_UP: f32 = 0.5;

/// 충돌 계산용으로 펼쳐 둔 지형
#[derive(Clone, Debug)]
pub struct Ground {
    width: i32,
    depth: i32,
    heights: Vec<f32>,
    water: Vec<bool>,
}

impl Ground {
    pub fn new(terrain: &Terrain, is_water: impl Fn(&str) -> bool) -> Self {
        let (width, depth) = (terrain.width() as i32, terrain.depth() as i32);
        let cells = (0..depth).flat_map(|z| (0..width).map(move |x| (x, z)));
        let (heights, water) = cells
            .map(|(x, z)| {
                let height = terrain.height(x, z).unwrap_or(0.0);
                (height, terrain.tile(x, z).is_some_and(&is_water))
            })
            .unzip();
        Self { width, depth, heights, water }
    }

    fn cell(&self, x: i32, z: i32) -> Option<usize> {
        (x >= 0 && z >= 0 && x < self.width && z < self.depth)
            .then(|| (z * self.width + x) as usize)
    }

    /// 한 점의 표면 높이. 지도 밖은 가장 가까운 칸을 씁니다.
    pub fn surface(&self, at: Vec2) -> f32 {
        let x = (at.x.floor() as i32).clamp(0, (self.width - 1).max(0));
        let z = (at.y.floor() as i32).clamp(0, (self.depth - 1).max(0));
        self.cell(x, z)
            .map_or(0.0, |i| self.heights[i] - if self.water[i] { WATER_DROP } else { 0.0 })
    }

    /// 원이 걸친 칸 중 가장 높은 표면
    pub fn support(&self, at: Vec2, radius: f32) -> f32 {
        self.touched(at, radius)
            .filter_map(|(x, z)| self.cell(x, z))
            .filter(|i| !self.water[*i])
            .map(|i| self.heights[i])
            .fold(f32::NEG_INFINITY, f32::max)
            .max(self.surface(at))
    }

    /// 높이 `y`에 서 있는 원이 이 자리에 있을 수 없는지
    pub fn blocks(&self, at: Vec2, radius: f32, y: f32) -> bool {
        self.touched(at, radius).any(|(x, z)| match self.cell(x, z) {
            None => true,
            Some(i) => self.water[i] || self.heights[i] > y + STEP_UP + 0.01,
        })
    }

    /// 원과 겹치는 칸들
    fn touched(&self, at: Vec2, radius: f32) -> impl Iterator<Item = (i32, i32)> + use<> {
        let (min, max) = ((at - radius).floor().as_ivec2(), (at + radius).floor().as_ivec2());
        (min.y..=max.y).flat_map(move |z| (min.x..=max.x).map(move |x| (x, z))).filter(
            move |(x, z)| {
                let corner = Vec2::new(*x as f32, *z as f32);
                let nearest = at.clamp(corner, corner + 1.0);
                nearest.distance_squared(at) < radius * radius
            },
        )
    }
}
