use super::*;

const RATE: f64 = 48000.0;

/// Rows of commands, filled up with zeros.
fn run(context: &Context, rows: &[&[f64]]) {
    let all = rows.iter().flat_map(|row| {
        let mut full = [0.0; COMMAND];
        full[..row.len()].copy_from_slice(row);
        full
    });
    context.run(&all.collect::<Vec<_>>());
}

fn loudest(samples: &[f32]) -> f32 {
    samples
        .iter()
        .fold(0.0, |most, value| most.max(value.abs()))
}

#[test]
fn a_tone_starts_fades_and_ends() {
    let context = Context::new(RATE);
    run(
        &context,
        &[
            &[1.0, 2.0, 2.0],                 // oscillator
            &[1.0, 3.0, 0.0],                 // gain
            &[2.0, 2.0, 3.0, 0.0, 0.0, -1.0], // connected
            &[2.0, 3.0, 0.0, 0.0, 0.0, -1.0], // to what is heard
            &[4.0, 2.0, 0.0, 1000.0],         // frequency
            &[5.0, 3.0, 0.0, 0.0, 0.5, 0.0],  // volume
            &[5.0, 3.0, 0.0, 1.0, 0.0, 0.2],  // fades until 0.2
            &[11.0, 2.0, 0.05, 0.0, -1.0],    // starts
            &[12.0, 2.0, 0.15],               // stops
        ],
    );
    let sound = &context.render(1, 9600)[0];
    assert_eq!(loudest(&sound[..2400]), 0.0);
    let (early, late) = (loudest(&sound[2400..2900]), loudest(&sound[6700..7200]));
    assert!((early - 0.375).abs() < 0.01, "{early}");
    assert!((late - 0.151).abs() < 0.01, "{late}");
    assert_eq!(loudest(&sound[7200..]), 0.0);
    assert_eq!(context.take_ended(), [2]);
    // A thousand turns per second cross 0 upwards a hundred times in 0.1 s.
    let turns = sound
        .windows(2)
        .filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0);
    assert!((98..=100).contains(&turns.count()));
}

#[test]
fn what_a_page_forgets_goes_when_it_is_silent() {
    let context = Context::new(RATE);
    run(
        &context,
        &[
            &[1.0, 2.0, 2.0],
            &[1.0, 3.0, 5.0],
            &[2.0, 2.0, 3.0, 0.0, 0.0, -1.0],
            &[2.0, 3.0, 0.0, 0.0, 0.0, -1.0],
            &[11.0, 2.0, 0.0, 0.0, -1.0],
            &[12.0, 2.0, 0.1],
            &[13.0, 2.0],
            &[13.0, 3.0],
        ],
    );
    let nodes = || lock(&context.shared.renderer).places.len();
    assert!(loudest(&context.render(2, 2400)[1]) > 0.1);
    assert_eq!(nodes(), 4);
    context.render(2, 9600);
    assert_eq!(nodes(), 2);
}

#[test]
fn echoes_are_what_the_long_way_gives() {
    let answer: Vec<f32> = (0..700)
        .map(|k| (k as f32 * 0.7).sin() / (1.0 + k as f32))
        .collect();
    let sound: Vec<f32> = (0..500).map(|k| (k as f32 * 0.31).cos()).collect();
    let context = Context::new(RATE);
    let samples = |list: &[f32]| Samples::new(RATE, vec![list.to_vec()]);
    context.keep(1, samples(&answer));
    context.keep(2, samples(&sound));
    run(
        &context,
        &[
            &[1.0, 2.0, 3.0],
            &[1.0, 3.0, 9.0],
            &[8.0, 2.0, 2.0],
            &[10.0, 3.0, 1.0, 0.0],
            &[2.0, 2.0, 3.0, 0.0, 0.0, -1.0],
            &[2.0, 3.0, 0.0, 0.0, 0.0, -1.0],
            &[11.0, 2.0, 0.0, 0.0, -1.0],
        ],
    );
    let heard = &context.render(1, 1300)[0];
    for (k, heard) in heard.iter().enumerate() {
        let part = (0..answer.len()).filter(|&at| at <= k && k - at < sound.len());
        let wanted: f32 = part.map(|at| answer[at] * sound[k - at]).sum();
        assert!(
            (heard - wanted).abs() < 1e-3,
            "{k}: {heard} and not {wanted}"
        );
    }
}

#[test]
fn a_device_plays_it_until_it_is_closed() {
    use crate::{device::Device, AudioSettings};
    use kira::backend::mock::{MockBackend, MockBackendSettings};
    use kira::AudioManager;

    // Another rate than the page's.
    let settings = MockBackendSettings { sample_rate: 44100 };
    let mut device = Device::open::<MockBackend>(settings, &AudioSettings::default()).unwrap();
    let context = Context::new(RATE);
    device.play_graph(context.clone()).unwrap();
    let mut advance = |blocks: usize| {
        for _ in 0..blocks {
            let manager = device.manager.downcast_mut::<AudioManager<MockBackend>>();
            let backend = manager.unwrap().backend_mut();
            backend.on_start_processing();
            backend.process();
        }
        device.sounds_playing()
    };
    assert_eq!(advance(345), 1);
    assert!((context.time() - 1.0).abs() < 0.01, "{}", context.time());
    context.close();
    assert_eq!(advance(20), 0);
}
