use fluffy_penguin::cge::Network;
use glam::{Vec2, vec2};

pub const LINKS: usize = 17;
pub const SENSES: usize = 18;
pub const ACTIONS: usize = 7;
pub const PEGS: usize = 5;
pub const CENTER: Vec2 = vec2(480., 270.);
pub const STEP: f32 = 1. / 60.;
pub const PEG_RADIUS: f32 = 18.;
pub const RING_RADIUS: f32 = 29.;
pub const GOAL_X: f32 = 116.;
pub const HALF_GOAL: f32 = 108.;
pub const COOLDOWN: u32 = 150;
pub const BUZZER: u32 = 60 * 90;
const ANCHOR: usize = 9;
const SPACING: f32 = 14.;
const CONTACT: f32 = 54.;
const WINDUP: u32 = 14;
const BRACE: u32 = 115;

pub fn home(team: usize) -> Vec2 {
    vec2(if team == 0 { 65. } else { 895. }, CENTER.y)
}

#[derive(Clone, Copy, Default)]
pub struct Command {
    pub steer: Vec2,
    pub snap: bool,
    pub open: bool,
    pub peg: bool,
}

pub struct Rope {
    pub pos: [Vec2; LINKS],
    old: [Vec2; LINKS],
    pub(crate) net: Network<f32>,
    pub intent: Command,
    pub curls: [f32; LINKS],
    pub velocity: Vec2,
    pub hooked: bool,
    pub lockout: u32,
    pub charge: u32,
    pub cool: u32,
    pub brace: u32,
    pub burst: u32,
    pub pull: f32,
    pub held: u32,
    pub jammed: bool,
}

fn confine(pt: &mut Vec2, radius: f32) {
    let half = vec2(345., 135.);
    let near = (*pt - CENTER).clamp(-half, half) + CENTER;
    *pt = near + (*pt - near).clamp_length_max(115. - radius);
}

fn avoid(pt: &mut Vec2, center: Vec2, radius: f32) {
    let diff = *pt - center;
    if diff.length_squared() < radius * radius {
        *pt = center + diff.try_normalize().unwrap_or(Vec2::Y) * radius;
    }
}

fn deflect(pt: &mut Vec2, pegs: &[Option<Vec2>; PEGS], radius: f32) {
    for p in pegs.iter().flatten() {
        avoid(pt, *p, PEG_RADIUS + radius);
    }
    confine(pt, radius);
}

impl Rope {
    fn new(team: usize, net: &Network<f32>) -> Self {
        let sign = if team == 0 { 1. } else { -1. };
        let pos = std::array::from_fn(|k| {
            let n = k as f32;
            CENTER + sign * vec2(-185. - n * 11.3, (n * 0.45).sin() * 21.)
        });
        Self {
            pos,
            old: pos,
            net: {
                let mut n = net.clone();
                n.reset_state();
                n
            },
            intent: Command::default(),
            curls: [0.; LINKS],
            velocity: Vec2::ZERO,
            hooked: false,
            lockout: 0,
            charge: 0,
            cool: 0,
            brace: 0,
            burst: 0,
            pull: 0.,
            held: 0,
            jammed: false,
        }
    }

    fn decide(&mut self, observations: &[f32; SENSES], side: f32) {
        self.net.update_input(observations);
        let out = self.net.evaluate();
        self.intent = Command {
            steer: side * vec2(out[0], out[1]),
            open: out[2] < 0.,
            snap: out[3] > 0.,
            peg: out[4] > 0.,
        };
        for (j, curl) in self.curls[1..LINKS - 1].iter_mut().enumerate() {
            let t = j as f32 / (LINKS - 3) as f32;
            *curl = (out[5] * (1. - t) + out[6] * t).clamp(-1., 1.);
        }
    }

    fn move_body(&mut self, team: usize, pegs: &[Option<Vec2>; PEGS]) {
        let anchor = pegs[3 + team].filter(|_| self.brace > 0);
        for i in 1..LINKS {
            let delta = (self.pos[i] - self.old[i]).clamp_length_max(9.) * 0.91;
            self.old[i] = self.pos[i];
            let axis = (self.pos[i - 1] - self.pos[i]).normalize_or_zero();
            self.pos[i] += delta + axis.perp() * (self.curls[i] * 0.65);
        }
        for _ in 0..5 {
            for i in 1..LINKS {
                let diff = self.pos[i] - self.pos[i - 1];
                let correction = diff - diff.try_normalize().unwrap_or(Vec2::X) * SPACING;
                let f = if i == 1 || (anchor.is_some() && i == ANCHOR + 1) {
                    0.
                } else if anchor.is_some() && i == ANCHOR {
                    1.
                } else {
                    0.5
                };
                self.pos[i - 1] += correction * f;
                self.pos[i] -= correction * (1. - f);
            }
            for i in 1..LINKS {
                if i == ANCHOR
                    && let Some(pin) = anchor
                {
                    self.pos[i] = pin;
                    self.old[i] = pin;
                    continue;
                }
                for j in 0..i.saturating_sub(1) {
                    let prev = self.pos[j];
                    avoid(&mut self.pos[i], prev, 16.);
                }
                for (j, post) in pegs.iter().enumerate() {
                    if let Some(p) = post {
                        if j == team + 3 && anchor.is_some() && i.abs_diff(ANCHOR) <= 2 {
                            continue;
                        }
                        avoid(&mut self.pos[i], *p, PEG_RADIUS + 8.);
                    }
                }
                confine(&mut self.pos[i], 9.);
            }
        }
    }

    fn wrapped(&self, team: usize, pegs: &[Option<Vec2>; PEGS]) -> bool {
        for (index, peg) in pegs.iter().enumerate() {
            let Some(p) = peg else { continue };
            if index == 3 + team {
                continue;
            }
            let mut first = None;
            for pos in self.pos {
                let delta = pos - *p;
                if delta.length_squared() > 39. * 39. {
                    first = None;
                } else {
                    let n = delta.normalize_or_zero();
                    if n.dot(*first.get_or_insert(n)) < -0.35 {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn can_brace(&self, team: usize, ring: Vec2, pegs: &[Option<Vec2>; PEGS]) -> bool {
        let pt = self.pos[ANCHOR];
        pegs[3 + team].is_none()
            && self.lockout == 0
            && pt.distance(ring) > 64.
            && pegs.iter().flatten().all(|p| pt.distance(*p) > 52.)
            && pt.distance(self.pos[0]) > 45.
    }

    fn advance(
        &mut self,
        mut cmd: Command,
        team: usize,
        ring: Vec2,
        pegs: &mut [Option<Vec2>; PEGS],
    ) -> (Vec2, Vec2) {
        self.cool = self.cool.saturating_sub(1);
        self.lockout = self.lockout.saturating_sub(1);
        self.brace = self.brace.saturating_sub(1);
        self.burst = self.burst.saturating_sub(1);
        let socket = 3 + team;
        if cmd.peg && self.can_brace(team, ring, pegs) {
            pegs[socket] = Some(self.pos[ANCHOR]);
            self.brace = BRACE;
        }
        self.jammed = self.wrapped(team, pegs);
        if !cmd.steer.is_finite() {
            cmd.steer = Vec2::ZERO
        }
        let dir = cmd.steer.clamp_length_max(1.);
        if cmd.open && self.hooked {
            self.release(0)
        }
        if cmd.snap && self.cool == 0 && self.hooked {
            self.charge = WINDUP;
            self.cool = COOLDOWN;
        }
        let slack = self.charge > 0;
        let speed = if self.lockout > 0 {
            140.
        } else if slack {
            115.
        } else if self.hooked {
            235.
        } else {
            315.
        };
        self.velocity = self.velocity.lerp(dir * speed, 0.22);
        let head = &mut self.pos[0];
        *head += self.velocity * STEP;
        if self.brace > 0
            && let Some(peg) = pegs[socket]
        {
            *head = peg + (*head - peg).clamp_length_max(SPACING * ANCHOR as f32);
        }
        deflect(head, pegs, 17.);
        let dist = head.distance(ring);
        if !cmd.open && self.lockout == 0 && dist < CONTACT {
            self.hooked = true
        }
        let mut pull = Vec2::ZERO;
        let mut impulse = Vec2::ZERO;
        if self.hooked {
            self.held += 1;
            let away = (*head - ring).try_normalize().unwrap_or(Vec2::ZERO);
            let grip = (self.curls[1..LINKS - 1].iter().sum::<f32>() / (LINKS - 2) as f32).abs();
            let power = (0.91 + 0.21 * grip + if self.brace > 0 { 0.33 } else { 0. })
                * if self.jammed { 0.46 } else { 1. };
            if !slack {
                let reach = ((dist - 38.) / 26.).clamp(0., 1.);
                pull = away * reach * power;
            }
            if self.charge == 1 {
                let aim = dir.normalize_or_zero();
                let strength = if self.brace > 0 {
                    780.
                } else {
                    let set = (self.held.saturating_sub(WINDUP) as f32 / 36.).min(1.);
                    210. + 265. * set
                };
                impulse = aim * strength * (0.93 + 0.14 * grip);
                self.burst = 18;
                self.brace = 0;
            }
            self.charge = self.charge.saturating_sub(1);
            *head = ring + away * dist.clamp(43., if slack { 93. } else { 68. });
            deflect(head, pegs, 17.);
        } else {
            self.held = 0;
        }
        self.pull = pull.length();
        if self.brace > 0
            && let Some(pin) = pegs[socket]
            && self.pos[0].distance(pin) > SPACING * ANCHOR as f32 + 5.
        {
            self.release(10);
            pull = Vec2::ZERO;
            self.pull = 0.;
            self.pos[0] = pin + (self.pos[0] - pin).clamp_length_max(SPACING * ANCHOR as f32);
            deflect(&mut self.pos[0], pegs, 17.);
        }
        self.move_body(team, pegs);
        (pull, impulse)
    }

    fn release(&mut self, ticks: u32) {
        self.hooked = false;
        self.lockout = ticks;
        self.charge = 0;
        self.held = 0;
        self.brace = 0;
    }
}

pub struct Court {
    pub ropes: [Rope; 2],
    pub pegs: [Option<Vec2>; PEGS],
    pub ring: Vec2,
    pub velocity: Vec2,
    pub tick: u32,
}

impl Court {
    pub fn new(blue: &Network<f32>, red: &Network<f32>, layout: usize) -> Self {
        let gap = [116., 136., 100.][layout % 3];
        let offset = [0., 62., -50.][layout % 3];
        Self {
            ropes: [Rope::new(0, blue), Rope::new(1, red)],
            pegs: [
                Some(CENTER + vec2(-151. + offset, -gap)),
                Some(CENTER + vec2(151. - offset, gap)),
                Some(
                    CENTER
                        + vec2(
                            0.,
                            if layout.is_multiple_of(2) {
                                155.
                            } else {
                                -155.
                            },
                        ),
                ),
                None,
                None,
            ],
            ring: CENTER,
            velocity: Vec2::ZERO,
            tick: 0,
        }
    }

    pub(crate) fn observe(&self, team: usize, side: f32) -> [f32; SENSES] {
        let me = &self.ropes[team];
        let other = &self.ropes[1 - team];
        let head = me.pos[0];
        let ring = (self.ring - head) * side / 160.;
        let goal = (home(team) - self.ring) * side / 480.;
        let rival = (other.pos[0] - head) * side / 360.;
        let nearest = self.pegs.iter().flatten().min_by(|p, q| {
            p.distance_squared(head)
                .total_cmp(&q.distance_squared(head))
        });
        let post = nearest.map_or(Vec2::ZERO, |p| (*p - head) * side / 220.);
        let v = self.velocity * side / 320.;
        let axis = me.pos[0] - me.pos[LINKS - 1];
        let mid = me.pos[LINKS / 2] - me.pos[LINKS - 1];
        let bit = |b: bool| if b { 1. } else { 0. };
        [
            ring.x,
            ring.y,
            goal.x,
            goal.y,
            rival.x,
            rival.y,
            post.x,
            post.y,
            v.x,
            v.y,
            bit(me.hooked),
            bit(other.hooked),
            me.cool as f32 / COOLDOWN as f32,
            bit(self.pegs[3 + team].is_some()),
            bit(other.charge > 0),
            me.pull,
            axis.perp_dot(mid) / 14000.,
            (me.held as f32 / 36.).min(1.),
        ]
    }

    pub fn compete(&mut self, human: Option<Command>) -> Option<usize> {
        if self.tick.is_multiple_of(6) {
            let left = self.observe(0, 1.);
            let right = self.observe(1, -1.);
            self.ropes[0].decide(&left, 1.);
            self.ropes[1].decide(&right, -1.);
        }
        self.step([human.unwrap_or(self.ropes[0].intent), self.ropes[1].intent])
    }

    pub fn step(&mut self, inputs: [Command; 2]) -> Option<usize> {
        self.tick += 1;
        let mut force = Vec2::ZERO;
        let mut hit = [Vec2::ZERO; 2];
        for i in 0..2 {
            let (pull, snap) = self.ropes[i].advance(inputs[i], i, self.ring, &mut self.pegs);
            force += pull;
            hit[i] = snap;
        }
        for i in 0..2 {
            if hit[i] != Vec2::ZERO && hit[1 - i] == Vec2::ZERO && self.ropes[1 - i].hooked {
                let rival = &mut self.ropes[1 - i];
                let stun = if rival.brace > 0 { 10 } else { 32 };
                rival.release(stun);
                rival.velocity = -hit[i] * 0.50;
            }
        }
        self.velocity =
            (self.velocity * 0.877 + force * 15. + hit[0] + hit[1]).clamp_length_max(800.);
        self.ring += self.velocity * STEP;
        for peg in self.pegs.iter().flatten() {
            let delta = self.ring - *peg;
            if delta.length() < RING_RADIUS + PEG_RADIUS {
                let normal = delta.try_normalize().unwrap_or(Vec2::Y);
                avoid(&mut self.ring, *peg, RING_RADIUS + PEG_RADIUS);
                self.velocity -= normal * 1.35 * self.velocity.dot(normal).min(0.);
            }
        }
        let old = self.ring;
        confine(&mut self.ring, RING_RADIUS);
        if old != self.ring {
            let normal = (old - self.ring).normalize_or_zero();
            self.velocity -= normal * 1.35 * self.velocity.dot(normal).max(0.);
        }
        for rope in &mut self.ropes {
            if rope.hooked && rope.pos[0].distance(self.ring) > 111. {
                rope.release(20)
            }
        }
        if self.tick >= BUZZER {
            return self.territory();
        }
        self.goal()
    }

    pub(crate) fn territory(&self) -> Option<usize> {
        (self.ring.x != CENTER.x).then_some(usize::from(self.ring.x > CENTER.x))
    }

    pub fn goal(&self) -> Option<usize> {
        if (self.ring.y - CENTER.y).abs() > HALF_GOAL {
            return None;
        }
        if self.ring.x <= GOAL_X {
            Some(0)
        } else if self.ring.x >= 960. - GOAL_X {
            Some(1)
        } else {
            None
        }
    }
}
