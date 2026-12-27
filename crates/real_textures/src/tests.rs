use crate::{ball, Ball, Cover, Look, TextureKind, TextureRecipe};

fn small(kind: TextureKind, look: Look) -> TextureRecipe {
    let mut recipe = TextureRecipe::new(kind, look);
    recipe.size = if look == Look::PixelArt { 32 } else { 96 };
    recipe
}

/// The largest step between two columns that lie next to each other.
fn step(drawn: &[u8], size: usize, left: usize, right: usize) -> f32 {
    let sum: i32 = (0..size)
        .map(|y| (drawn[(y * size + left) * 4] as i32 - drawn[(y * size + right) * 4] as i32).abs())
        .sum();
    sum as f32 / size as f32
}

#[test]
fn every_kind_is_drawn_in_every_look_without_a_seam() {
    for kind in TextureKind::ALL {
        for look in Look::ALL {
            let drawn = small(kind, look).draw();
            let size = drawn.size as usize;
            assert_eq!(drawn.color.len(), size * size * 4, "{kind:?} {look:?}");
            let plain = drawn
                .color
                .chunks(4)
                .all(|pixel| pixel == &drawn.color[..4]);
            assert!(!plain, "{kind:?} {look:?} is one color");
            assert!(drawn.depth.is_finite());
            // Where the picture meets itself, it changes no more than elsewhere.
            let most = (0..size - 1)
                .map(|x| step(&drawn.height, size, x, x + 1))
                .fold(0.0, f32::max);
            let seam = step(&drawn.height, size, size - 1, 0);
            assert!(
                seam <= most * 1.25 + 3.0,
                "{kind:?} {look:?}: {seam} at the seam, {most} at most"
            );
            assert_eq!(
                drawn.glow.is_some(),
                kind == TextureKind::Lava,
                "{kind:?} {look:?}"
            );
        }
    }
}

#[test]
fn the_same_recipe_draws_the_same_and_another_seed_does_not() {
    let recipe = small(TextureKind::Bricks, Look::Stylized);
    assert_eq!(recipe.draw(), recipe.draw());
    let other = TextureRecipe {
        seed: 2,
        ..recipe.clone()
    };
    assert_ne!(recipe.draw(), other.draw());
}

#[test]
fn covers_change_what_they_lie_on() {
    let bare = small(TextureKind::Cobblestones, Look::Realistic);
    let before = bare.draw();
    for cover in Cover::ALL.into_iter().skip(1) {
        let covered = TextureRecipe {
            cover,
            ..bare.clone()
        };
        assert_ne!(covered.draw(), before, "{cover:?}");
    }
}

#[test]
fn strange_numbers_do_no_harm() {
    let recipe = TextureRecipe {
        size: 0,
        across: 0,
        variety: f32::NAN,
        gaps: 9.0,
        relief: f32::INFINITY,
        meters: -1.0,
        cover: Cover::Water,
        cover_amount: 5.0,
        ..TextureRecipe::default()
    };
    assert_eq!(recipe.draw().size, 32);
}

#[test]
fn a_ball_is_round_and_see_through_around() {
    let drawn = small(TextureKind::Rock, Look::Stylized).draw();
    let picture = ball(
        &drawn,
        &Ball {
            size: 32,
            ..Ball::default()
        },
    );
    assert_eq!(picture[3], 0);
    assert_eq!(picture[(16 * 32 + 16) * 4 + 3], 255);
}

#[test]
fn recipes_are_kept_in_files() {
    let mut recipe = small(TextureKind::Lava, Look::PixelArt);
    recipe.colors = Some(recipe.palette());
    let text = ron::to_string(&recipe).unwrap();
    assert_eq!(ron::from_str::<TextureRecipe>(&text).unwrap(), recipe);
}
