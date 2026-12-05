//! Generated-by-hand static scenario for the cp.livive.net snapshot test.

use crate::machine::{
    Event, InvoiceFixture, InvoiceStatus, JobDetailFixture, JobFixture, JobStatus, LineItemFixture,
    MessageFixture, QuoteFixture, QuoteStatus, Role, Scenario, UserFixture, ViewStep, Visibility,
};

const CREATED: &str = "Dec 5, 2026, 03:23 AM";

/// All seeded users.
pub static USERS: &[UserFixture] = &[
    UserFixture {
        id: 1,
        role: Role::Admin,
        name: "Admin Owner",
        email: "admin@cp.livive.net",
    },
    UserFixture {
        id: 2,
        role: Role::Technician,
        name: "Tech One",
        email: "tech1@cp.livive.net",
    },
    UserFixture {
        id: 3,
        role: Role::Technician,
        name: "Tech Two",
        email: "tech2@cp.livive.net",
    },
    UserFixture {
        id: 4,
        role: Role::Customer,
        name: "Client One",
        email: "client1@cp.livive.net",
    },
    UserFixture {
        id: 5,
        role: Role::Customer,
        name: "Client Two",
        email: "client2@cp.livive.net",
    },
    UserFixture {
        id: 6,
        role: Role::Customer,
        name: "Client Three",
        email: "client3@cp.livive.net",
    },
];

/// Jobs in API display order: newest id first.
pub static JOBS: &[JobFixture] = &[
    JobFixture {
        id: 3,
        title: "Stair Runner Installation",
        address: "789 Pine Road, Springfield",
        description: "Install a carpet stair runner with binding on the main staircase.",
        status: JobStatus::Pending,
        customer_id: 6,
        customer_name: "Client Three",
        technician_id: Some(2),
        technician_name: Some("Tech One"),
        created_at: CREATED,
    },
    JobFixture {
        id: 2,
        title: "Bedroom Carpet Replacement",
        address: "456 Oak Avenue, Springfield",
        description: "Replace worn carpet in two upstairs bedrooms with new stain-resistant carpet.",
        status: JobStatus::Scheduled,
        customer_id: 5,
        customer_name: "Client Two",
        technician_id: Some(3),
        technician_name: Some("Tech Two"),
        created_at: CREATED,
    },
    JobFixture {
        id: 1,
        title: "Living Room & Hallway Carpet Install",
        address: "123 Maple Street, Springfield",
        description: "Remove existing carpet and install new carpet in the living room and hallway, including disposal.",
        status: JobStatus::InProgress,
        customer_id: 4,
        customer_name: "Client One",
        technician_id: Some(2),
        technician_name: Some("Tech One"),
        created_at: CREATED,
    },
];

/// Messages on job 1.
pub static JOB_1_MESSAGES: &[MessageFixture] = &[
    MessageFixture {
        sender_name: "Client One",
        visibility: Visibility::Shared,
        body: "Hi! What time will the installer arrive on Monday?",
        created_at: CREATED,
    },
    MessageFixture {
        sender_name: "Admin Owner",
        visibility: Visibility::Shared,
        body: "Tech One will arrive between 9 and 10am on Monday.",
        created_at: CREATED,
    },
    MessageFixture {
        sender_name: "Admin Owner",
        visibility: Visibility::Internal,
        body: "Subfloor is uneven near the hallway — bring extra padding.",
        created_at: CREATED,
    },
    MessageFixture {
        sender_name: "Tech One",
        visibility: Visibility::Shared,
        body: "On my way, ETA about 15 minutes.",
        created_at: CREATED,
    },
];

/// Quote line items for job 1.
pub static JOB_1_QUOTE_ITEMS: &[LineItemFixture] = &[
    LineItemFixture {
        description: "Carpet — living room",
        quantity: 180,
        unit: "sq ft",
        unit_price_cents: 350,
    },
    LineItemFixture {
        description: "Carpet — hallway",
        quantity: 60,
        unit: "sq ft",
        unit_price_cents: 350,
    },
    LineItemFixture {
        description: "Installation labor",
        quantity: 1,
        unit: "job",
        unit_price_cents: 45_000,
    },
];

/// Invoice line items for job 1.
pub static JOB_1_INVOICE_ITEMS: &[LineItemFixture] = JOB_1_QUOTE_ITEMS;

/// Detail records used by the scenario.
pub static DETAILS: &[JobDetailFixture] = &[JobDetailFixture {
    job_id: 1,
    messages: JOB_1_MESSAGES,
    quote: Some(QuoteFixture {
        status: QuoteStatus::Approved,
        items: JOB_1_QUOTE_ITEMS,
    }),
    invoice: Some(InvoiceFixture {
        status: InvoiceStatus::Draft,
        items: JOB_1_INVOICE_ITEMS,
        total_cents: 129_000,
    }),
}];

const LOGIN: &[Event] = &[Event::ShowLogin];
const ADMIN_DASHBOARD: &[Event] = &[
    Event::ShowLogin,
    Event::Login(Role::Admin),
    Event::ShowDashboard,
];
const ADMIN_JOB_DETAIL: &[Event] = &[
    Event::ShowLogin,
    Event::Login(Role::Admin),
    Event::ShowDashboard,
    Event::ShowJob(1),
];
const TECHNICIAN_DASHBOARD: &[Event] = &[
    Event::ShowLogin,
    Event::Login(Role::Technician),
    Event::ShowDashboard,
];
const CUSTOMER_DASHBOARD: &[Event] = &[
    Event::ShowLogin,
    Event::Login(Role::Customer),
    Event::ShowDashboard,
];
const CUSTOMER_JOB_DETAIL: &[Event] = &[
    Event::ShowLogin,
    Event::Login(Role::Customer),
    Event::ShowDashboard,
    Event::ShowJob(1),
];

/// One step per golden snapshot.
pub static VIEWS: &[ViewStep] = &[
    ViewStep {
        name: "login",
        at_ms: 0,
        events: LOGIN,
    },
    ViewStep {
        name: "admin-dashboard",
        at_ms: 500,
        events: ADMIN_DASHBOARD,
    },
    ViewStep {
        name: "admin-job-detail",
        at_ms: 1500,
        events: ADMIN_JOB_DETAIL,
    },
    ViewStep {
        name: "technician-dashboard",
        at_ms: 2500,
        events: TECHNICIAN_DASHBOARD,
    },
    ViewStep {
        name: "customer-dashboard",
        at_ms: 3500,
        events: CUSTOMER_DASHBOARD,
    },
    ViewStep {
        name: "customer-quote",
        at_ms: 4500,
        events: CUSTOMER_JOB_DETAIL,
    },
];

/// The complete scenario.
pub static SCENARIO: Scenario = Scenario {
    users: USERS,
    jobs: JOBS,
    details: DETAILS,
    views: VIEWS,
};
