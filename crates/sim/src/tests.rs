use super::*;

/// 가운데 벽(높이 2), 계단(0.5씩), 물이 있는 작은 지도
fn scene(entities: &str) -> Scene {
    Scene::from_json(&format!(
        r#"{{
          "name": "t", "tileset": "t.json",
          "terrain": {{
            "legend": {{"g": "grass", "w": "water"}},
            "tiles":   ["gggggggg", "gggggggg", "gggggggg", "ggggggww"],
            "heights": ["00000000", "00004000", "00123400", "00000000"]
          }},
          "entities": [{entities}]
        }}"#
    ))
    .unwrap()
}

const HERO: &str = r#"{"id": "hero", "pos": [1.5, 1.5], "body": {"radius": 0.3},
                       "mover": {"kind": "player", "speed": 3.0}}"#;

fn world(scene: &Scene) -> World {
    assert_eq!(scene.validate(), []);
    World::new(scene, |tile| tile == "water")
}

fn run(world: &mut World, scene: &Scene, direction: Vec2, seconds: f32) {
    for _ in 0..(seconds / STEP) as usize {
        world.step(scene, Input { direction, ..Default::default() });
    }
}

fn pos(world: &World, id: &str) -> Vec3 {
    world.ecs.get::<&Position>(world.find(id).unwrap()).unwrap().now
}

#[test]
fn walks_at_the_requested_speed() {
    let scene = scene(&HERO.replace("[1.5, 1.5]", "[0.5, 0.5]"));
    let mut world = world(&scene);
    run(&mut world, &scene, Vec2::X, 1.0);
    let x = pos(&world, "hero").x;
    assert!((3.0..3.5).contains(&x), "1초에 약 3칸: {x}");
}

#[test]
fn wall_stops_but_allows_sliding() {
    let scene = scene(HERO);
    let mut world = world(&scene);
    run(&mut world, &scene, Vec2::X, 2.0);
    let at = pos(&world, "hero");
    assert!((3.6..=3.701).contains(&at.x), "벽(x=4) 앞에서 멈춤: {at}");
    assert_eq!(at.y, 0.0);
    run(&mut world, &scene, Vec2::new(1.0, -1.0), 2.0);
    assert!(pos(&world, "hero").x > 5.0, "벽을 타고 돌아 나감");
}

#[test]
fn climbs_half_steps_and_falls_off_ledges() {
    let scene = scene(&HERO.replace("[1.5, 1.5]", "[0.5, 2.5]"));
    let mut world = world(&scene);
    run(&mut world, &scene, Vec2::X, 1.5);
    let at = pos(&world, "hero");
    assert!(at.y > 1.4, "반 칸 계단을 올라감: {at}");
    run(&mut world, &scene, Vec2::X, 2.0);
    let at = pos(&world, "hero");
    assert!(at.x > 6.0 && at.y == 0.0, "반대편으로 떨어짐: {at}");
}

#[test]
fn water_and_map_edge_block() {
    let scene = scene(&HERO.replace("[1.5, 1.5]", "[4.5, 3.5]"));
    let mut world = world(&scene);
    run(&mut world, &scene, Vec2::new(1.0, 0.4), 2.0);
    let at = pos(&world, "hero");
    assert!(at.x <= 5.701 && at.z <= 3.701, "물과 지도 끝에서 멈춤: {at}");
}

#[test]
fn bodies_push_apart_but_fixed_ones_stay() {
    let tree = r#"{"id": "tree", "pos": [3.0, 0.5], "body": {"radius": 0.4, "fixed": true}}"#;
    let scene = scene(&format!("{}, {tree}", HERO.replace("[1.5, 1.5]", "[0.5, 0.5]")));
    let mut world = world(&scene);
    run(&mut world, &scene, Vec2::X, 2.0);
    let (hero, tree) = (pos(&world, "hero"), pos(&world, "tree"));
    assert_eq!((tree.x, tree.z), (3.0, 0.5));
    assert!(hero.distance(tree) > 0.69, "겹치지 않음: {hero}");
}

#[test]
fn patrol_visits_points_and_skips_unreachable_ones() {
    let guard = r#"{"id": "guard", "pos": [0.5, 0.5], "body": {"radius": 0.3},
        "mover": {"kind": "patrol", "points": [[2.5, 0.5], [7.5, 3.5], [0.5, 1.5]],
                  "speed": 2.0, "wait": 0.1}}"#;
    let scene = scene(guard);
    let mut world = world(&scene);
    let mut reached = [false; 2];
    for _ in 0..60 * 20 {
        world.step(&scene, Input::default());
        let at = pos(&world, "guard");
        reached[0] |= at.distance(Vec3::new(2.5, 0.0, 0.5)) < 0.1;
        reached[1] |= reached[0] && at.distance(Vec3::new(0.5, 0.0, 1.5)) < 0.1;
    }
    assert_eq!(reached, [true, true], "물속 지점은 건너뛰고 계속 순찰");
}

#[test]
fn same_input_gives_identical_result() {
    let cat = r#"{"id": "cat", "pos": [2.5, 0.8], "body": {"radius": 0.2},
                  "mover": {"kind": "wander", "range": 2.0}}"#;
    let scene = scene(&format!("{HERO}, {cat}"));
    let play = || {
        let mut world = world(&scene);
        for i in 0..900 {
            let direction = Vec2::from_angle(i as f32 * 0.02);
            world.step(&scene, Input { direction, run: i % 100 > 50, ..Default::default() });
        }
        world.actors()
    };
    assert_eq!(play(), play());
}

#[test]
fn reload_keeps_the_player_where_they_are() {
    let old = scene(HERO);
    let mut world = world(&old);
    run(&mut world, &old, Vec2::X, 0.5);
    let before = pos(&world, "hero");

    let mut new = old.clone();
    new.environment.sun.elevation = 10.0;
    let kept = world.reload(&old, &new, |t| t == "water");
    assert_eq!(pos(&kept, "hero"), before);

    new.entities[0].pos = [0.5, 0.5];
    let moved = world.reload(&old, &new, |t| t == "water");
    assert_eq!(pos(&moved, "hero"), Vec3::new(0.5, 0.0, 0.5), "파일에서 옮기면 그 위치로");
}

#[test]
fn camera_settles_on_its_target() {
    let mut scene = scene(HERO);
    scene.camera.follow = Some("hero".into());
    let mut world = world(&scene);
    run(&mut world, &scene, Vec2::NEG_X, 1.0);
    run(&mut world, &scene, Vec2::ZERO, 2.0);
    assert!(world.camera.focus(1.0).distance(pos(&world, "hero")) < 0.01);
}

/// 주인공 바로 오른쪽에 대사가 있는 소녀
fn talk_scene() -> Scene {
    let girl = r#"{"id": "girl", "pos": [2.3, 1.5], "body": {"radius": 0.3},
        "mover": {"kind": "wander", "range": 3.0},
        "talk": {"name": "소녀", "lines": ["안녕!", "좋은 밤이야."], "again": ["또 왔네."]}}"#;
    scene(&format!("{HERO}, {girl}"))
}

fn press(world: &mut World, scene: &Scene) {
    world.step(scene, Input { action: true, ..Default::default() });
}

#[test]
fn talking_shows_letters_one_by_one_then_moves_on() {
    let scene = talk_scene();
    let mut world = world(&scene);
    assert_eq!(world.talk_target(&scene), Some(1));
    press(&mut world, &scene);
    assert_eq!(world.events(), [Event::TalkStart]);
    let dialogue = world.dialogue().unwrap();
    assert_eq!((dialogue.text(), dialogue.shown()), ("안녕!", 0));

    run(&mut world, &scene, Vec2::ZERO, 0.06);
    assert_eq!(world.dialogue().unwrap().shown(), 1, "한 글자씩");
    press(&mut world, &scene);
    assert!(world.dialogue().unwrap().finished(), "누르면 끝까지 나옴");
    press(&mut world, &scene);
    assert_eq!(world.dialogue().unwrap().text(), "좋은 밤이야.");
    press(&mut world, &scene);
    press(&mut world, &scene);
    assert_eq!(world.dialogue(), None);
}

#[test]
fn second_talk_uses_the_other_lines() {
    let scene = talk_scene();
    let mut world = world(&scene);
    for _ in 0..5 {
        press(&mut world, &scene);
    }
    assert_eq!(world.dialogue(), None);
    press(&mut world, &scene);
    assert_eq!(world.dialogue().unwrap().text(), "또 왔네.");
}

#[test]
fn both_stand_still_and_face_each_other_while_talking() {
    let scene = talk_scene();
    let mut world = world(&scene);
    press(&mut world, &scene);
    run(&mut world, &scene, Vec2::NEG_X, 0.3);
    let before = (pos(&world, "hero"), pos(&world, "girl"));
    run(&mut world, &scene, Vec2::NEG_X, 3.0);
    let after = (pos(&world, "hero"), pos(&world, "girl"));
    assert!(before.0.distance(after.0) < 0.01 && before.1.distance(after.1) < 0.01);
    let facing: Vec<_> = world.actors().iter().map(|a| a.facing).collect();
    assert_eq!(facing, [Facing::Left, Facing::Right], "소녀는 왼쪽, 주인공은 오른쪽을 봄");
}

#[test]
fn nobody_nearby_means_no_talk() {
    let mut scene = talk_scene();
    scene.entities[1].pos = [7.0, 0.5];
    let mut world = world(&scene);
    press(&mut world, &scene);
    assert_eq!(world.dialogue(), None);
}

#[test]
fn footsteps_follow_the_walk_cycle() {
    let scene = scene(&HERO.replace("[1.5, 1.5]", "[0.5, 0.5]"));
    let mut world = world(&scene);
    let mut steps = 0;
    for _ in 0..120 {
        world.step(&scene, Input { direction: Vec2::X, ..Default::default() });
        steps += world.events().len();
    }
    assert!((6..=9).contains(&steps), "2초 동안 약 8걸음: {steps}");
}

#[test]
fn editing_another_entity_does_not_close_the_dialogue() {
    let old = talk_scene();
    let mut world = world(&old);
    press(&mut world, &old);
    let mut new = old.clone();
    new.environment.fog.density = 0.0;
    let kept = world.reload(&old, &new, |t| t == "water");
    assert_eq!(kept.dialogue().unwrap().text(), "안녕!");
    new.entities[1].talk.as_mut().unwrap().lines = vec!["바뀐 대사".into()];
    assert_eq!(world.reload(&old, &new, |t| t == "water").dialogue(), None);
}

/// 고르고, 기억하고, 기억에 따라 다른 말을 하는 소녀
fn choice_scene() -> Scene {
    let girl = r#"{"id": "girl", "pos": [2.3, 1.5],
        "talk": {"lines": ["도와줄래?"], "again": ["부탁해."],
          "choices": [
            {"text": "응", "lines": ["고마워!"], "set": {"helping": 1}},
            {"text": "나중에", "ask_again": true}
          ],
          "cases": [{"when": "cat_found", "lines": ["찾았구나!"], "set": {"cat_found": 0, "friend": 1}}]}}"#;
    scene(&format!("{HERO}, {girl}"))
}

/// 말을 걸어 대답을 고를 수 있을 때까지 넘깁니다.
fn ask(world: &mut World, scene: &Scene) {
    press(world, scene);
    press(world, scene);
    assert!(world.dialogue().unwrap().choosing().is_some());
    run(world, scene, Vec2::ZERO, 0.4);
}

#[test]
fn choosing_an_answer_is_remembered() {
    let scene = choice_scene();
    let mut world = world(&scene);
    ask(&mut world, &scene);
    press(&mut world, &scene);
    assert_eq!(world.dialogue().unwrap().text(), "고마워!");
    assert!(!world.memory.has("helping"), "대화가 끝나야 기억함");
    press(&mut world, &scene);
    press(&mut world, &scene);
    assert_eq!((world.dialogue(), world.memory.get("helping")), (None, 1));

    press(&mut world, &scene);
    assert_eq!(world.dialogue().unwrap().text(), "부탁해.");
}

#[test]
fn one_tilt_moves_one_answer_and_later_asks_again() {
    let scene = choice_scene();
    let mut world = world(&scene);
    let cursor = |w: &World| w.dialogue().unwrap().choosing().unwrap().1;
    // 아래를 누른 채 말을 걸어도 대답이 바로 옮겨 가지 않습니다.
    let down = Input { direction: Vec2::Y, ..Default::default() };
    world.step(&scene, Input { action: true, ..down });
    world.step(&scene, Input { action: true, ..down });
    world.step(&scene, Input { action: true, ..down });
    assert_eq!(world.dialogue().unwrap().text(), "도와줄래?", "나오자마자 누른 것은 무시");
    run(&mut world, &scene, Vec2::Y, 0.2);
    assert_eq!(cursor(&world), 0);
    run(&mut world, &scene, Vec2::ZERO, 0.1);
    run(&mut world, &scene, Vec2::Y, 0.5);
    assert_eq!(cursor(&world), 1, "누르고 있어도 한 칸");
    press(&mut world, &scene);
    assert_eq!(world.dialogue(), None);
    ask(&mut world, &scene);
    assert_eq!(world.dialogue().unwrap().text(), "도와줄래?");
}

#[test]
fn memory_picks_the_matching_case_and_zero_forgets() {
    let scene = choice_scene();
    let mut world = world(&scene);
    world.memory.set("cat_found", 1);
    for _ in 0..3 {
        press(&mut world, &scene);
    }
    assert_eq!(world.dialogue(), None);
    assert_eq!((world.memory.get("cat_found"), world.memory.get("friend")), (0, 1));
    press(&mut world, &scene);
    assert_eq!(world.dialogue().unwrap().text(), "도와줄래?", "아직 이 대화는 한 적이 없음");
}

#[test]
fn answers_can_be_picked_directly() {
    let scene = choice_scene();
    let mut world = world(&scene);
    press(&mut world, &scene);
    let pick = |i| Input { pick: Some(i), ..Default::default() };
    world.step(&scene, pick(1));
    assert!(world.dialogue().is_some(), "아직 고를 때가 아니면 무시");
    press(&mut world, &scene);
    world.step(&scene, pick(9));
    assert!(world.dialogue().is_some(), "없는 번호는 무시");
    world.step(&scene, pick(1));
    assert_eq!(world.dialogue(), None);
}

fn doors(world: &mut World, scene: &Scene, direction: Vec2, seconds: f32) -> usize {
    let mut count = 0;
    for _ in 0..(seconds / STEP) as usize {
        world.step(scene, Input { direction, ..Default::default() });
        count += world.events().iter().filter(|e| matches!(e, Event::Door { .. })).count();
    }
    count
}

#[test]
fn door_opens_only_when_walking_into_it() {
    let door = r#"{"id": "door", "pos": [3.5, 0.4],
        "door": {"scene": "house", "to": "exit", "enter": "up"}}"#;
    let scene = scene(&format!("{}, {door}", HERO.replace("[1.5, 1.5]", "[2.0, 0.4]")));
    let mut world = world(&scene);
    assert_eq!(doors(&mut world, &scene, Vec2::X, 1.0), 0, "앞을 지나가기만 하면 안 열림");
    world.place_player(&scene, Vec2::new(3.5, 1.5), Facing::Up);
    assert_eq!(doors(&mut world, &scene, Vec2::NEG_Y, 1.0), 1, "벽에 붙어 계속 걸어도 한 번만");
}

#[test]
fn arriving_in_a_doorway_does_not_bounce_back() {
    let door = r#"{"id": "door", "pos": [1.5, 0.4],
        "door": {"scene": "house", "to": "exit", "enter": "up"}}"#;
    let scene = scene(&format!("{HERO}, {door}"));
    let mut world = world(&scene);
    world.place_player(&scene, Vec2::new(1.5, 0.4), Facing::Up);
    assert_eq!(
        doors(&mut world, &scene, Vec2::NEG_Y, 0.5),
        0,
        "누르고 있던 방향키로 되돌아가지 않음"
    );
    assert_eq!(doors(&mut world, &scene, Vec2::ZERO, 0.2), 0);
    assert_eq!(doors(&mut world, &scene, Vec2::NEG_Y, 0.3), 1);
}

#[test]
fn memory_survives_json() {
    let mut memory = Memory::default();
    memory.set("coins", 7);
    memory.set("gone", 1);
    memory.set("gone", 0);
    let text = serde_json::to_string(&memory).unwrap();
    assert_eq!(text, r#"{"coins":7}"#);
    assert_eq!(serde_json::from_str::<Memory>(&text).unwrap(), memory);
}
