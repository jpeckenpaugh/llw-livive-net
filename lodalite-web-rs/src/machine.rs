//! Scenario data model, phases, events, and the state machine reducer.

use core::fmt;

/// The three application roles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Owner/admin role.
    Admin,
    /// Field technician role.
    Technician,
    /// Customer/client role.
    Customer,
}

impl Role {
    /// Human-readable role label used in the top bar.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Admin => "Admin",
            Self::Technician => "Technician",
            Self::Customer => "Customer",
        }
    }

    /// Lower-case route segment.
    pub const fn path(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Technician => "technician",
            Self::Customer => "customer",
        }
    }

    /// Wire value used by the API.
    pub const fn wire(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Technician => "technician",
            Self::Customer => "customer",
        }
    }
}

/// Job status values from the API contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobStatus {
    /// Not started.
    Pending,
    /// Scheduled.
    Scheduled,
    /// Work in progress.
    InProgress,
    /// Finished.
    Completed,
}

impl JobStatus {
    /// Display label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pending => "Pending",
            Self::Scheduled => "Scheduled",
            Self::InProgress => "In Progress",
            Self::Completed => "Completed",
        }
    }

    /// Lower-case wire value.
    pub const fn wire(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Scheduled => "scheduled",
            Self::InProgress => "in_progress",
            Self::Completed => "completed",
        }
    }

    /// Lower-case select-option label (underscores become spaces).
    pub const fn option_label(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Scheduled => "scheduled",
            Self::InProgress => "in progress",
            Self::Completed => "completed",
        }
    }
}

/// Message visibility.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    /// Visible to every role on the job.
    Shared,
    /// Admin/technician only.
    Internal,
}

/// Quote status values used by the scenario.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuoteStatus {
    /// Draft.
    Draft,
    /// Sent to the customer.
    Sent,
    /// Approved by the customer.
    Approved,
    /// Rejected by the customer.
    Rejected,
}

impl QuoteStatus {
    /// Display label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Draft => "Draft",
            Self::Sent => "Sent",
            Self::Approved => "Approved",
            Self::Rejected => "Rejected",
        }
    }
}

/// Invoice status values used by the scenario.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvoiceStatus {
    /// Not issued.
    Draft,
    /// Sent to the customer.
    Sent,
    /// Paid.
    Paid,
}

impl InvoiceStatus {
    /// Display label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Draft => "Draft",
            Self::Sent => "Sent",
            Self::Paid => "Paid",
        }
    }

    /// Lower-case button label.
    pub const fn wire(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Sent => "sent",
            Self::Paid => "paid",
        }
    }
}

/// A user from the seeded API.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UserFixture {
    /// Numeric id.
    pub id: u32,
    /// Role.
    pub role: Role,
    /// Display name.
    pub name: &'static str,
    /// Email address.
    pub email: &'static str,
}

/// A job-list row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobFixture {
    /// Numeric id.
    pub id: u32,
    /// Job title.
    pub title: &'static str,
    /// Address.
    pub address: &'static str,
    /// Description.
    pub description: &'static str,
    /// Status.
    pub status: JobStatus,
    /// Customer id.
    pub customer_id: u32,
    /// Customer display name.
    pub customer_name: &'static str,
    /// Assigned technician id.
    pub technician_id: Option<u32>,
    /// Assigned technician display name.
    pub technician_name: Option<&'static str>,
    /// Preformatted creation timestamp.
    pub created_at: &'static str,
}

/// A message on a job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MessageFixture {
    /// Sender display name.
    pub sender_name: &'static str,
    /// Visibility.
    pub visibility: Visibility,
    /// Message body.
    pub body: &'static str,
    /// Preformatted timestamp.
    pub created_at: &'static str,
}

/// One quote or invoice line item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineItemFixture {
    /// Description.
    pub description: &'static str,
    /// Quantity.
    pub quantity: u32,
    /// Unit label.
    pub unit: &'static str,
    /// Unit price in cents.
    pub unit_price_cents: i64,
}

/// A quote with its line items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuoteFixture {
    /// Status.
    pub status: QuoteStatus,
    /// Line items.
    pub items: &'static [LineItemFixture],
}

/// An invoice with its line items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvoiceFixture {
    /// Status.
    pub status: InvoiceStatus,
    /// Line items.
    pub items: &'static [LineItemFixture],
    /// Total in cents.
    pub total_cents: i64,
}

/// Detail data for one job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobDetailFixture {
    /// Job id.
    pub job_id: u32,
    /// Messages in display order.
    pub messages: &'static [MessageFixture],
    /// Quote, when present.
    pub quote: Option<QuoteFixture>,
    /// Invoice, when present.
    pub invoice: Option<InvoiceFixture>,
}

/// Events that drive the reduced state machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Navigate to the login view.
    ShowLogin,
    /// Authenticate as a role.
    Login(Role),
    /// Navigate to the role dashboard.
    ShowDashboard,
    /// Navigate to a job detail.
    ShowJob(u32),
}

/// Current phase of the reduced application.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// No view selected yet.
    Idle,
    /// Login view.
    Login,
    /// Role dashboard.
    Dashboard,
    /// Job detail.
    JobDetail,
}

/// A read-only view of the machine state after a transition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State<'a> {
    /// Current phase.
    pub phase: Phase,
    /// Authenticated user, if any.
    pub user: Option<&'a UserFixture>,
    /// Selected job, if any.
    pub job: Option<&'a JobFixture>,
    /// Selected job detail, if any.
    pub detail: Option<&'a JobDetailFixture>,
    /// Number of events applied.
    pub transitions: u32,
}

/// The complete static scenario consumed by the machine.
#[derive(Debug)]
pub struct Scenario {
    /// All seeded users.
    pub users: &'static [UserFixture],
    /// All seeded jobs, in API display order.
    pub jobs: &'static [JobFixture],
    /// Detail records for jobs used by the scenario.
    pub details: &'static [JobDetailFixture],
    /// One step per golden snapshot.
    pub views: &'static [ViewStep],
}

/// A named view and the prefix of events needed to reach it.
#[derive(Debug)]
pub struct ViewStep {
    /// Snapshot filename stem.
    pub name: &'static str,
    /// Canonical scheduled time in milliseconds from scenario start.
    pub at_ms: u64,
    /// Events replayed from a fresh machine.
    pub events: &'static [Event],
}

/// The inspectable state machine.
#[derive(Debug)]
pub struct Machine<'a> {
    scenario: &'a Scenario,
    phase: Phase,
    user: Option<&'a UserFixture>,
    job: Option<&'a JobFixture>,
    detail: Option<&'a JobDetailFixture>,
    transitions: u32,
}

impl<'a> Machine<'a> {
    /// Create a freshly booted machine.
    pub const fn new(scenario: &'a Scenario) -> Self {
        Self {
            scenario,
            phase: Phase::Idle,
            user: None,
            job: None,
            detail: None,
            transitions: 0,
        }
    }

    /// Apply one event and return the resulting phase.
    pub fn step(&mut self, event: Event) -> Phase {
        match event {
            Event::ShowLogin => {
                self.phase = Phase::Login;
                self.user = None;
                self.job = None;
                self.detail = None;
            }
            Event::Login(role) => {
                self.user = self.scenario.users.iter().find(|user| user.role == role);
                self.phase = Phase::Dashboard;
                self.job = None;
                self.detail = None;
            }
            Event::ShowDashboard => {
                self.phase = Phase::Dashboard;
                self.job = None;
                self.detail = None;
            }
            Event::ShowJob(id) => {
                self.job = self.scenario.jobs.iter().find(|job| job.id == id);
                self.detail = self
                    .scenario
                    .details
                    .iter()
                    .find(|detail| detail.job_id == id);
                self.phase = Phase::JobDetail;
            }
        }
        self.transitions += 1;
        self.phase
    }

    /// Inspect the current state without consuming the machine.
    pub const fn state(&self) -> State<'a> {
        State {
            phase: self.phase,
            user: self.user,
            job: self.job,
            detail: self.detail,
            transitions: self.transitions,
        }
    }

    /// The scenario backing this machine.
    pub const fn scenario(&self) -> &'a Scenario {
        self.scenario
    }

    /// The active user, if any.
    pub const fn user(&self) -> Option<&'a UserFixture> {
        self.user
    }

    /// The active job, if any.
    pub const fn job(&self) -> Option<&'a JobFixture> {
        self.job
    }

    /// The active job detail, if any.
    pub const fn detail(&self) -> Option<&'a JobDetailFixture> {
        self.detail
    }

    /// Render the current view into a formatter.
    pub fn render(&self, out: &mut impl fmt::Write) -> fmt::Result {
        crate::render::render_machine(self, out)
    }
}
