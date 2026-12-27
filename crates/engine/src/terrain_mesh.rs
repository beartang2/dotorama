//! 높이 격자와 지붕을 삼각형으로 바꿉니다.

use dotorama_render::WorldVertex;
use dotorama_scene::{Entity, Roof, Scene, Terrain, TileDef, TileKind, Tileset, WATER_DROP};
use glam::{Vec2, Vec3};

/// 지도 가장자리에서 아래로 내려가는 단면의 깊이. 디오라마 받침처럼 보입니다.
const BASE: f32 = -2.5;

pub struct Mesh {
    pub vertices: Vec<WorldVertex>,
    pub indices: Vec<u32>,
    /// 칸마다 [표면 높이, 물이면 1]
    pub heights: Vec<[f32; 2]>,
}

/// 네 꼭짓점: 왼쪽 위, 오른쪽 위, 왼쪽 아래, 오른쪽 아래
struct Quad {
    corners: [Vec3; 4],
    uv: [Vec2; 4],
    normal: Vec3,
    layer: u32,
    openness: [f32; 4],
    water: Water,
}

/// 값의 뜻은 [`WorldVertex::water`]에 있습니다.
#[derive(Clone, Copy)]
enum Water {
    None = 0,
    Surface = 1,
    Fall = 2,
    EdgeFall = 3,
}

impl Mesh {
    fn quad(&mut self, quad: &Quad) {
        let base = self.vertices.len() as u32;
        for i in 0..4 {
            self.vertices.push(WorldVertex {
                position: quad.corners[i],
                normal: quad.normal,
                uv: quad.uv[i],
                layer: quad.layer,
                openness: quad.openness[i],
                water: f32::from(quad.water as u8),
            });
        }
        // 구석 어두움이 한쪽 대각선으로만 번지지 않게, 더 고른 대각선으로 나눕니다.
        let [a, b, c, d] = quad.openness;
        let split = if a + d >= b + c { [0, 1, 3, 0, 3, 2] } else { [0, 1, 2, 1, 3, 2] };
        self.indices.extend(split.map(|i| base + i));
    }
}

struct Ground<'a> {
    terrain: &'a Terrain,
    tileset: &'a Tileset,
}

impl Ground<'_> {
    fn tile(&self, x: i32, z: i32) -> Option<&TileDef> {
        self.tileset.tiles.get(self.terrain.tile(x, z)?)
    }

    fn is_water(&self, x: i32, z: i32) -> bool {
        self.tile(x, z).is_some_and(|t| t.kind == TileKind::Water)
    }

    fn surface(&self, x: i32, z: i32) -> Option<f32> {
        let drop = if self.is_water(x, z) { WATER_DROP } else { 0.0 };
        Some(self.terrain.height(x, z)? - drop)
    }

    /// 꼭짓점에 닿은 세 이웃 칸이 높을수록 어두워집니다.
    fn corner_openness(&self, x: i32, z: i32, height: f32, dx: i32, dz: i32) -> f32 {
        let raised = |x, z| self.surface(x, z).is_some_and(|h| h > height + 0.2);
        let (a, b) = (raised(x + dx, z), raised(x, z + dz));
        let count =
            if a && b { 3 } else { [a, b, raised(x + dx, z + dz)].iter().filter(|r| **r).count() };
        [1.0, 0.78, 0.6, 0.45][count]
    }
}

pub fn build(scene: &Scene, tileset: &Tileset) -> Mesh {
    let terrain = &scene.terrain;
    let ground = Ground { terrain, tileset };
    let (width, depth) = (terrain.width() as i32, terrain.depth() as i32);
    let mut mesh = Mesh { vertices: Vec::new(), indices: Vec::new(), heights: Vec::new() };
    for z in 0..depth {
        for x in 0..width {
            let (Some(tile), Some(height)) = (ground.tile(x, z), ground.surface(x, z)) else {
                mesh.heights.push([0.0, 0.0]);
                continue;
            };
            let water = tile.kind == TileKind::Water;
            mesh.heights.push([height, f32::from(u8::from(water))]);
            top(&mut mesh, &ground, tile, x, z, height, water);
            for side in SIDES {
                wall(&mut mesh, &ground, tile, x, z, height, side);
            }
        }
    }
    for entity in &scene.entities {
        if let Some(roof) = &entity.roof {
            let at = Vec2::from_array(entity.pos);
            let y = ground.surface(at.x as i32, at.y as i32).unwrap_or(0.0) + entity.lift;
            add_roof(&mut mesh, tileset, entity, roof, y);
        }
    }
    mesh
}

fn top(mesh: &mut Mesh, ground: &Ground<'_>, tile: &TileDef, x: i32, z: i32, y: f32, water: bool) {
    let (fx, fz) = (x as f32, z as f32);
    let open = |dx, dz| if water { 1.0 } else { ground.corner_openness(x, z, y, dx, dz) };
    mesh.quad(&Quad {
        corners: [
            Vec3::new(fx, y, fz),
            Vec3::new(fx + 1.0, y, fz),
            Vec3::new(fx, y, fz + 1.0),
            Vec3::new(fx + 1.0, y, fz + 1.0),
        ],
        uv: UNIT,
        normal: Vec3::Y,
        layer: pick(&tile.top, x, z, 0),
        openness: [open(-1, -1), open(1, -1), open(-1, 1), open(1, 1)],
        water: if water { Water::Surface } else { Water::None },
    });
}

/// (이웃 방향, 왼쪽 꼭짓점, 오른쪽 꼭짓점). 바깥에서 벽을 봤을 때 기준입니다.
type Side = ([i32; 2], [f32; 2], [f32; 2]);
const SIDES: [Side; 4] = [
    ([0, 1], [0.0, 1.0], [1.0, 1.0]),
    ([1, 0], [1.0, 1.0], [1.0, 0.0]),
    ([-1, 0], [0.0, 0.0], [0.0, 1.0]),
    ([0, -1], [1.0, 0.0], [0.0, 0.0]),
];

fn wall(
    mesh: &mut Mesh,
    ground: &Ground<'_>,
    tile: &TileDef,
    x: i32,
    z: i32,
    height: f32,
    ([dx, dz], left, right): Side,
) {
    let neighbor = ground.surface(x + dx, z + dz);
    let bottom = neighbor.unwrap_or(BASE);
    if height <= bottom {
        return;
    }
    // 벽 밑동은 땅과 만나는 곳이라 어둡고, 지도 바깥 단면은 아래로 갈수록 어두워집니다.
    let open_at = |y: f32| match neighbor {
        Some(_) => 0.55 + 0.45 * ((y - bottom) / 0.9).clamp(0.0, 1.0),
        None => (1.0 + y.min(0.0) / -BASE).clamp(0.15, 1.0),
    };
    let water = match (tile.kind, neighbor) {
        (TileKind::Solid, _) => Water::None,
        (TileKind::Water, Some(_)) => Water::Fall,
        (TileKind::Water, None) => Water::EdgeFall,
    };
    let point = |[ox, oz]: [f32; 2], y: f32| Vec3::new(x as f32 + ox, y, z as f32 + oz);
    let mut from = height;
    let mut row = 0;
    while from > bottom + 1e-4 {
        let to = (from - 1.0).max(bottom);
        let set = match &tile.side_top {
            Some(first) if row == 0 => first,
            _ => &tile.side,
        };
        let v = from - to;
        mesh.quad(&Quad {
            corners: [point(left, from), point(right, from), point(left, to), point(right, to)],
            uv: [Vec2::ZERO, Vec2::X, Vec2::new(0.0, v), Vec2::new(1.0, v)],
            normal: Vec3::new(dx as f32, 0.0, dz as f32),
            layer: pick(set, x + dx * 7, z + dz * 7, row + 1),
            openness: [open_at(from), open_at(from), open_at(to), open_at(to)],
            water,
        });
        from = to;
        row += 1;
    }
}

const UNIT: [Vec2; 4] = [Vec2::ZERO, Vec2::X, Vec2::Y, Vec2::ONE];

/// 여러 장 중 하나를 칸마다 고정된 방식으로 고릅니다. 첫 장이 바탕이라 더 자주 나옵니다.
fn pick(set: &[u32], x: i32, z: i32, salt: i32) -> u32 {
    let mut h = (x.wrapping_mul(374_761_393)
        ^ z.wrapping_mul(668_265_263)
        ^ salt.wrapping_mul(974_711)) as u32;
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    let extra = set.len() as u32 - 1;
    if extra == 0 || h % 100 < 62 { set[0] } else { set[1 + (h / 100 % extra) as usize] }
}

/// 용마루가 좌우로 놓인 박공지붕. 앞쪽 경사가 카메라를 봅니다.
fn add_roof(mesh: &mut Mesh, tileset: &Tileset, entity: &Entity, roof: &Roof, y: f32) {
    const THICKNESS: f32 = 0.14;
    let [w, d] = roof.size;
    let over = roof.overhang;
    let (x0, x1) = (entity.pos[0] - over, entity.pos[0] + w + over);
    let middle = entity.pos[1] + d * 0.5;
    let run = d * 0.5;
    // 처마는 경사를 따라 벽 밖으로 더 내려갑니다.
    let slope = roof.height / run.max(0.01);
    let eave = y - slope * over;
    let ridge = y + roof.height;
    let reach = run + over;
    let length = (reach * reach + (ridge - eave).powi(2)).sqrt();
    let cover = tileset.tiles[&roof.tile].top[0];
    let edge = tileset.tiles[&roof.tile].side[0];
    let gable = tileset.tiles[&roof.gable].side[0];

    for toward in [1.0, -1.0] {
        let z = middle + reach * toward;
        let normal = Vec3::new(0.0, reach, (ridge - eave) * toward).normalize();
        let up = Vec3::Y * THICKNESS;
        let (a, b) = if toward > 0.0 { (x0, x1) } else { (x1, x0) };
        mesh.quad(&Quad {
            corners: [
                Vec3::new(a, ridge, middle) + up,
                Vec3::new(b, ridge, middle) + up,
                Vec3::new(a, eave, z) + up,
                Vec3::new(b, eave, z) + up,
            ],
            uv: [
                Vec2::ZERO,
                Vec2::new(x1 - x0, 0.0),
                Vec2::new(0.0, length),
                Vec2::new(x1 - x0, length),
            ],
            normal,
            layer: cover,
            openness: [1.0; 4],
            water: Water::None,
        });
        mesh.quad(&Quad {
            corners: [
                Vec3::new(a, eave, z) + up,
                Vec3::new(b, eave, z) + up,
                Vec3::new(a, eave, z),
                Vec3::new(b, eave, z),
            ],
            uv: [
                Vec2::ZERO,
                Vec2::new(x1 - x0, 0.0),
                Vec2::new(0.0, THICKNESS),
                Vec2::new(x1 - x0, THICKNESS),
            ],
            normal: Vec3::Z * toward,
            layer: edge,
            openness: [0.8; 4],
            water: Water::None,
        });
    }
    for (wall_x, roof_x, side) in [(entity.pos[0], x0, -1.0), (entity.pos[0] + w, x1, 1.0)] {
        let (front, back) = (entity.pos[1] + d, entity.pos[1]);
        // 벽 위 삼각형: 꼭대기 두 점을 겹쳐 사각형으로 표현합니다.
        let peak = Vec3::new(wall_x, ridge, middle);
        mesh.quad(&Quad {
            corners: [peak, peak, Vec3::new(wall_x, y, back), Vec3::new(wall_x, y, front)],
            uv: [
                Vec2::new(run, 0.0),
                Vec2::new(run, 0.0),
                Vec2::new(0.0, roof.height),
                Vec2::new(d, roof.height),
            ],
            normal: Vec3::X * side,
            layer: gable,
            openness: [0.7, 0.7, 1.0, 1.0],
            water: Water::None,
        });
        // 지붕 옆 두께
        for toward in [1.0, -1.0] {
            let top = Vec3::new(roof_x, ridge, middle);
            let low = Vec3::new(roof_x, eave, middle + reach * toward);
            let up = Vec3::Y * THICKNESS;
            mesh.quad(&Quad {
                corners: [top + up, low + up, top, low],
                uv: [
                    Vec2::ZERO,
                    Vec2::new(length, 0.0),
                    Vec2::new(0.0, THICKNESS),
                    Vec2::new(length, THICKNESS),
                ],
                normal: Vec3::X * side,
                layer: edge,
                openness: [1.0; 4],
                water: Water::None,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tileset() -> Tileset {
        serde_json::from_str(
            r#"{"image": "t.png", "tile_size": 16, "tiles": {
                "grass": {"top": [0, 1, 2], "side": [3], "side_top": [4]},
                "water": {"top": [5], "side": [5], "kind": "water"}
            }}"#,
        )
        .unwrap()
    }

    fn scene(tiles: &str, heights: &str) -> Scene {
        let rows =
            |text: &str| serde_json::to_string(&text.split('/').collect::<Vec<_>>()).unwrap();
        Scene::from_json(&format!(
            r#"{{"name": "t", "tileset": "t.json", "terrain": {{
                "legend": {{"g": "grass", "w": "water"}},
                "tiles": {}, "heights": {}}}}}"#,
            rows(tiles),
            rows(heights)
        ))
        .unwrap()
    }

    fn faces(mesh: &Mesh, normal: Vec3) -> usize {
        mesh.vertices.chunks(4).filter(|q| q[0].normal == normal).count()
    }

    #[test]
    fn hidden_walls_between_equal_cells_are_skipped() {
        let mesh = build(&scene("ggg/ggg/ggg", "000/000/000"), &tileset());
        assert_eq!(faces(&mesh, Vec3::Y), 9);
        // 바깥 단면만: 한 변 3칸 × 깊이 2.5를 3단으로
        assert_eq!(faces(&mesh, Vec3::Z), 9);
        assert_eq!(mesh.heights.len(), 9);
    }

    #[test]
    fn raised_block_darkens_the_ground_next_to_it() {
        let mesh = build(&scene("ggg/ggg/ggg", "000/040/000"), &tileset());
        let quad =
            mesh.vertices.chunks(4).find(|q| q[0].position == Vec3::new(1.0, 0.0, 2.0)).unwrap();
        assert!(quad[0].openness < 1.0 && quad[2].openness == 1.0);
        let wall: Vec<_> = mesh
            .vertices
            .chunks(4)
            .filter(|q| q[0].normal == Vec3::Z && q[0].position.z == 2.0)
            .collect();
        assert_eq!(
            wall.iter().map(|q| q[0].layer).collect::<Vec<_>>(),
            [4, 3],
            "맨 윗줄만 side_top"
        );
    }

    #[test]
    fn water_sits_below_the_shore() {
        let mesh = build(&scene("gw", "00"), &tileset());
        assert_eq!(mesh.heights, [[0.0, 0.0], [-WATER_DROP, 1.0]]);
        assert!(mesh.vertices.iter().any(|v| v.water == 1.0 && v.position.y == -WATER_DROP));
    }

    #[test]
    fn every_triangle_points_at_a_real_vertex() {
        let mut scene = scene("gggg/gggg/gggg", "0000/0440/0000");
        scene.entities = serde_json::from_str(
            r#"[{"id": "house", "pos": [1, 1],
                 "roof": {"size": [2, 1], "height": 1, "tile": "grass", "gable": "grass"}}]"#,
        )
        .unwrap();
        let mesh = build(&scene, &tileset());
        assert!(mesh.indices.iter().all(|i| (*i as usize) < mesh.vertices.len()));
        let highest = mesh.vertices.iter().map(|v| v.position.y).fold(f32::MIN, f32::max);
        assert!((3.0..3.3).contains(&highest), "벽 2 + 지붕 1 + 두께: {highest}");
        assert!(mesh.vertices.iter().all(|v| (v.normal.length() - 1.0).abs() < 1e-4));
    }
}
