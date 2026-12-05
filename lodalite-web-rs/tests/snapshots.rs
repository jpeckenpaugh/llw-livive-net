use lodalite_web::{render_view, Event, Machine, Phase, Role, TextSink, SCENARIO};

const GOLDENS: &[(&str, &str)] = &[
    ("login", include_str!("../golden/login.txt")),
    (
        "admin-dashboard",
        include_str!("../golden/admin-dashboard.txt"),
    ),
    (
        "admin-job-detail",
        include_str!("../golden/admin-job-detail.txt"),
    ),
    (
        "technician-dashboard",
        include_str!("../golden/technician-dashboard.txt"),
    ),
    (
        "customer-dashboard",
        include_str!("../golden/customer-dashboard.txt"),
    ),
    (
        "customer-quote",
        include_str!("../golden/customer-quote.txt"),
    ),
];

#[test]
fn rendered_views_match_goldens() {
    for (name, expected) in GOLDENS {
        let view = SCENARIO
            .views
            .iter()
            .find(|view| view.name == *name)
            .unwrap_or_else(|| panic!("missing view {name}"));
        let mut sink = TextSink::<16_384>::new();
        render_view(&SCENARIO, view, &mut sink)
            .unwrap_or_else(|_| panic!("render overflow for {name}"));
        assert_eq!(sink.as_str(), *expected, "snapshot mismatch: {name}");
    }
}

#[test]
fn state_transitions_are_inspectable() {
    let mut machine = Machine::new(&SCENARIO);
    assert_eq!(machine.state().phase, Phase::Idle);

    machine.step(Event::ShowLogin);
    assert_eq!(machine.state().phase, Phase::Login);
    assert!(machine.state().user.is_none());

    machine.step(Event::Login(Role::Admin));
    assert_eq!(machine.state().user.unwrap().name, "Admin Owner");

    machine.step(Event::ShowDashboard);
    assert_eq!(machine.state().phase, Phase::Dashboard);

    machine.step(Event::ShowJob(1));
    let state = machine.state();
    assert_eq!(state.phase, Phase::JobDetail);
    assert_eq!(state.transitions, 4);
    assert_eq!(
        state.job.unwrap().title,
        "Living Room & Hallway Carpet Install"
    );
    assert_eq!(state.detail.unwrap().job_id, 1);
}
