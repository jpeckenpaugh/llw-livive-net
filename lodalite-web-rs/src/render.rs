//! Text rendering for the reduced views.

use core::fmt;

use crate::machine::{
    InvoiceFixture, InvoiceStatus, JobDetailFixture, JobFixture, JobStatus, LineItemFixture,
    Machine, Phase, QuoteFixture, QuoteStatus, Role, Scenario, UserFixture, ViewStep, Visibility,
};
use crate::text::write_money;

/// Browser page title.
const APP_TITLE: &str = "cp.livive.net — Client Portal";
/// Top-bar brand.
const BRAND: &str = "cp.livive.net";
/// Admin-only report link.
const BUILD_REPORT: &str = "Build report";

/// Replay one view's event prefix from a fresh machine and render it.
pub fn render_view(scenario: &Scenario, view: &ViewStep, out: &mut impl fmt::Write) -> fmt::Result {
    let mut machine = Machine::new(scenario);
    for event in view.events {
        machine.step(*event);
    }
    machine.render(out)
}

/// Render the machine's current phase.
pub fn render_machine(machine: &Machine<'_>, out: &mut impl fmt::Write) -> fmt::Result {
    let scenario = machine.scenario();
    match machine.state().phase {
        Phase::Login => render_login(out),
        Phase::Dashboard => {
            let Some(user) = machine.user() else {
                return Err(fmt::Error);
            };
            render_dashboard(scenario, out, user)
        }
        Phase::JobDetail => {
            let Some(user) = machine.user() else {
                return Err(fmt::Error);
            };
            let Some(job) = machine.job() else {
                return Err(fmt::Error);
            };
            let Some(detail) = machine.detail() else {
                return Err(fmt::Error);
            };
            render_job_detail(scenario, out, user, job, detail)
        }
        Phase::Idle => Ok(()),
    }
}

fn write_header(
    out: &mut impl fmt::Write,
    path: impl fmt::Display,
    user: Option<&UserFixture>,
) -> fmt::Result {
    writeln!(out, "{APP_TITLE}")?;
    writeln!(out, "{path}")?;
    writeln!(out)?;
    writeln!(out, "{BRAND}")?;
    if let Some(user) = user {
        writeln!(out, "{}", user.name)?;
        writeln!(out, "{}", user.role.label())?;
        if user.role == Role::Admin {
            writeln!(out, "{BUILD_REPORT}")?;
        }
        writeln!(out, "Log out")?;
    }
    Ok(())
}

fn render_login(out: &mut impl fmt::Write) -> fmt::Result {
    write_header(out, "/login", None)?;
    writeln!(out)?;
    writeln!(out, "Client Portal & Field Service Manager")?;
    writeln!(out)?;
    writeln!(out, "EMAIL")?;
    writeln!(out, "PASSWORD")?;
    writeln!(out, "Sign in")?;
    writeln!(out, "DEMO ACCOUNTS")?;
    for label in [
        "Admin Owner",
        "Tech One",
        "Tech Two",
        "Client One",
        "Client Two",
        "Client Three",
    ] {
        writeln!(out, "{label}")?;
    }
    Ok(())
}

fn render_dashboard(
    scenario: &Scenario,
    out: &mut impl fmt::Write,
    user: &UserFixture,
) -> fmt::Result {
    match user.role {
        Role::Admin => render_admin_dashboard(scenario, out, user),
        Role::Technician => render_technician_dashboard(scenario, out, user),
        Role::Customer => render_customer_dashboard(scenario, out, user),
    }
}

fn render_admin_dashboard(
    scenario: &Scenario,
    out: &mut impl fmt::Write,
    user: &UserFixture,
) -> fmt::Result {
    write_header(out, "/admin", Some(user))?;
    writeln!(out, "Admin dashboard")?;
    writeln!(out, "New Job")?;
    writeln!(out, "TITLE")?;
    writeln!(out, "ADDRESS")?;
    writeln!(out, "DESCRIPTION")?;
    writeln!(out, "CUSTOMER")?;
    writeln!(out, "Select customer…")?;
    for customer in scenario
        .users
        .iter()
        .filter(|item| item.role == Role::Customer)
    {
        writeln!(out, "{} ({})", customer.name, customer.email)?;
    }
    writeln!(out, "TECHNICIAN")?;
    writeln!(out, "Unassigned")?;
    for technician in scenario
        .users
        .iter()
        .filter(|item| item.role == Role::Technician)
    {
        writeln!(out, "{} ({})", technician.name, technician.email)?;
    }
    writeln!(out, "STATUS")?;
    for status in [
        JobStatus::Pending,
        JobStatus::Scheduled,
        JobStatus::InProgress,
        JobStatus::Completed,
    ] {
        writeln!(out, "{}", status.option_label())?;
    }
    writeln!(out, "Create job")?;
    writeln!(out, "All jobs")?;
    for job in scenario.jobs {
        write_job_card(out, job)?;
    }
    Ok(())
}

fn render_technician_dashboard(
    scenario: &Scenario,
    out: &mut impl fmt::Write,
    user: &UserFixture,
) -> fmt::Result {
    write_header(out, "/technician", Some(user))?;
    writeln!(out, "Technician dashboard")?;
    writeln!(out, "My assigned jobs")?;
    for job in scenario
        .jobs
        .iter()
        .filter(|job| job.technician_id == Some(user.id))
    {
        write_job_card(out, job)?;
    }
    Ok(())
}

fn render_customer_dashboard(
    scenario: &Scenario,
    out: &mut impl fmt::Write,
    user: &UserFixture,
) -> fmt::Result {
    write_header(out, "/customer", Some(user))?;
    writeln!(out, "My jobs")?;
    for job in scenario
        .jobs
        .iter()
        .filter(|job| job.customer_id == user.id)
    {
        write_job_card(out, job)?;
    }
    Ok(())
}

fn write_job_card(out: &mut impl fmt::Write, job: &JobFixture) -> fmt::Result {
    writeln!(out, "{}", job.title)?;
    writeln!(out, "{}", job.address)?;
    writeln!(out, "{}", job.status.label())?;
    writeln!(
        out,
        "{} · {}",
        job.customer_name,
        job.technician_name.unwrap_or("unassigned")
    )?;
    writeln!(out, "{}", job.created_at)
}

fn render_job_detail(
    scenario: &Scenario,
    out: &mut impl fmt::Write,
    user: &UserFixture,
    job: &JobFixture,
    detail: &JobDetailFixture,
) -> fmt::Result {
    write_header(
        out,
        JobPath {
            role: user.role.path(),
            id: job.id,
        },
        Some(user),
    )?;

    let customer = find_user(scenario, job.customer_id);
    let technician = job.technician_id.and_then(|id| find_user(scenario, id));

    writeln!(out, "← Back to {} dashboard", user.role.path())?;
    writeln!(out, "{}", job.title)?;
    writeln!(out, "{}", job.status.label())?;
    writeln!(out)?;
    writeln!(out, "{}", job.address)?;

    if job.description.is_empty() {
        writeln!(out)?;
    } else {
        writeln!(out)?;
        writeln!(out, "{}", job.description)?;
        writeln!(out)?;
    }

    writeln!(out, "CUSTOMER")?;
    if let Some(customer) = customer {
        writeln!(out, "{} ({})", customer.name, customer.email)?;
    } else {
        writeln!(out, "—")?;
    }
    writeln!(out, "TECHNICIAN")?;
    if let Some(technician) = technician {
        writeln!(out, "{} ({})", technician.name, technician.email)?;
    } else {
        writeln!(out, "Unassigned")?;
    }
    writeln!(out, "CREATED")?;
    writeln!(out, "{}", job.created_at)?;

    if user.role == Role::Admin {
        writeln!(out, "STATUS")?;
        for status in [
            JobStatus::Pending,
            JobStatus::Scheduled,
            JobStatus::InProgress,
            JobStatus::Completed,
        ] {
            writeln!(out, "{}", status.option_label())?;
        }
        writeln!(out, "TECHNICIAN")?;
        writeln!(out, "Unassigned")?;
        for technician in scenario
            .users
            .iter()
            .filter(|item| item.role == Role::Technician)
        {
            writeln!(out, "{}", technician.name)?;
        }
        writeln!(out, "Save")?;
    }

    writeln!(out, "Messages")?;
    writeln!(out, "Refresh")?;
    let include_internal = user.role != Role::Customer;
    for message in detail.messages {
        if message.visibility == Visibility::Internal && !include_internal {
            continue;
        }
        writeln!(out, "{}", message.sender_name)?;
        if message.visibility == Visibility::Internal {
            writeln!(out, "Internal")?;
        }
        writeln!(out, "{}", message.created_at)?;
        writeln!(out)?;
        writeln!(out, "{}", message.body)?;
        writeln!(out)?;
    }
    if user.role != Role::Customer {
        writeln!(out, "Shared")?;
        writeln!(out, "Internal note")?;
    }
    writeln!(out, "Send")?;

    if user.role != Role::Technician {
        write_quote(out, user.role, detail.quote.as_ref())?;
        write_invoice(out, user.role, detail.invoice.as_ref())?;
    }

    Ok(())
}

struct JobPath<'a> {
    role: &'a str,
    id: u32,
}

impl fmt::Display for JobPath<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "/{}/jobs/{}", self.role, self.id)
    }
}

fn find_user(scenario: &Scenario, id: u32) -> Option<&UserFixture> {
    scenario.users.iter().find(|user| user.id == id)
}

fn write_quote(out: &mut impl fmt::Write, role: Role, quote: Option<&QuoteFixture>) -> fmt::Result {
    writeln!(out, "Quote")?;
    let Some(quote) = quote else {
        if role == Role::Customer {
            writeln!(out, "No quote yet")?;
            writeln!(out, "Your quote will appear here once sent.")?;
        } else if role == Role::Admin {
            writeln!(out, "Create quote")?;
        }
        return Ok(());
    };

    writeln!(out, "{}", quote.status.label())?;
    write_line_item_table(out, quote.items, None)?;
    let total: i64 = quote
        .items
        .iter()
        .map(|item| i64::from(item.quantity) * item.unit_price_cents)
        .sum();
    write!(out, "Total\t")?;
    write_money(out, total)?;
    writeln!(out)?;

    if role == Role::Customer && matches!(quote.status, QuoteStatus::Draft | QuoteStatus::Sent) {
        writeln!(out, "Comment (optional)")?;
        writeln!(out, "Approve")?;
        writeln!(out, "Reject")?;
    }
    Ok(())
}

fn write_invoice(
    out: &mut impl fmt::Write,
    role: Role,
    invoice: Option<&InvoiceFixture>,
) -> fmt::Result {
    writeln!(out, "Invoice")?;
    let Some(invoice) = invoice else {
        if role == Role::Customer {
            writeln!(out, "No invoice yet")?;
            writeln!(out, "Your invoice will appear here once issued.")?;
        } else if role == Role::Admin {
            writeln!(out, "Create invoice")?;
        }
        return Ok(());
    };

    writeln!(out, "{}", invoice.status.label())?;
    write_line_item_table(out, invoice.items, Some(invoice.total_cents))?;
    if role == Role::Admin {
        writeln!(out, "Status:")?;
        for status in [
            InvoiceStatus::Draft,
            InvoiceStatus::Sent,
            InvoiceStatus::Paid,
        ] {
            writeln!(out, "{}", status.wire())?;
        }
    }
    Ok(())
}

fn write_line_item_table(
    out: &mut impl fmt::Write,
    items: &[LineItemFixture],
    total_cents: Option<i64>,
) -> fmt::Result {
    writeln!(out, "DESCRIPTION\tQTY\tUNIT\tUNIT PRICE\tAMOUNT")?;
    for item in items {
        write!(
            out,
            "{}\t{}\t{}\t",
            item.description, item.quantity, item.unit
        )?;
        write_money(out, item.unit_price_cents)?;
        write!(out, "\t")?;
        write_money(out, i64::from(item.quantity) * item.unit_price_cents)?;
        writeln!(out)?;
    }
    if let Some(total_cents) = total_cents {
        write!(out, "Total\t")?;
        write_money(out, total_cents)?;
        writeln!(out)?;
    }
    Ok(())
}
