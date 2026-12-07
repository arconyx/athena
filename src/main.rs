use crate::dice::roll;
use crate::quake::quake;
use log::{debug, info};
use poise::serenity_prelude::{self as serenity};
use sd_notify::NotifyState;
use std::{fs, sync::Arc};

mod dice;
mod errors;
mod quake;
mod reminders;

/// User data, which is stored and accessible in all command invocations
struct Data {
    database: Arc<reminders::ReminderDatabase>,
}

/// Helper type copied from the poise demo
/// I should probably figure out the details because we
/// use it eveywhere
type Context<'a> = poise::Context<'a, Data, errors::Error>;

/// Entry point. Setup and launch the bot.
#[tokio::main]
async fn main() {
    let _ = env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("error,athena=info,serenity=warn,poise=warn"),
    )
    // systemd logs timestamps for us
    .format_timestamp(None)
    .init();
    info!("Athena starting");

    // Load the discord token from a file named token supplied through
    // the systemd credentials directory.
    // If CREDENTIALS_DIRECTORY is unset then fallback on the DISCORD_TOKEN env
    // var. If that fails then panic.
    let raw_token = if let Ok(cred_dir) = std::env::var("CREDENTIALS_DIRECTORY") {
        let cred_file = format!("{cred_dir}/token");
        debug!("Loading Discord token from {cred_file}");
        fs::read_to_string(cred_file)
            .expect("Unable to read Discord token from $CREDENTIALS_DIRECTORY/token")
    } else {
        debug!("$CREDENTIALS_DIRECTORY not set, falling back on $DISCORD_TOKEN");
        std::env::var("DISCORD_TOKEN")
            .expect("$CREDENTIALS_DIRECTORY and $DISCORD_TOKEN not set. At least one is required.")
    };
    let token = raw_token.trim();

    // Load the database URL. If it doesn't exist return an empty string
    // which should mean we use the tokio-postgres defaults.
    let data_path = std::env::var("DATABASE_URL").expect("$DATABASE_URL not set");
    let database = Arc::new(
        reminders::ReminderDatabase::connect(data_path)
            .await
            .expect("Unable to connect to database"),
    );
    info!("Connected to database");

    // make a clone of the database for use in the closure below this needs to
    // happen here because rust spots errors if we try to `database.clone` in
    // the framework setup well there'll be an actual reason, but i'm just
    // trusting the compiler
    let db = database.clone();

    // prepare the bot frameowrk
    let framework = poise::Framework::builder()
        .options(poise::FrameworkOptions {
            // REGISTER COMMANDS HERE
            commands: vec![quake(), reminders::remindme(), roll()],
            // register our custom error handler too
            on_error: |error| Box::pin(errors::on_error(error)),
            // and fall back to the default for everything else
            ..Default::default()
        })
        .setup(|ctx, _ready, framework| {
            Box::pin(async move {
                poise::builtins::register_globally(ctx, &framework.options().commands).await?;
                // Failures will be handled by systemd if it doesn't hear from us
                let _ = sd_notify::notify(&[NotifyState::Ready]);
                info!("Discord client ready");
                // Setup the user data struct
                Ok(Data { database: db })
            })
        })
        .build();

    // create the bot client
    let intents = serenity::GatewayIntents::non_privileged();
    let mut client = serenity::ClientBuilder::new(token, intents)
        .framework(framework)
        .await
        .expect("Unable to create serenity client for Discord");

    // Spawn the reminder tasks
    // We do it now so we can pass it the bot and reuse its cache
    reminders::spawn_reminder_tasks(database.clone(), client.http.clone()).await;

    // Pacify the systemd watchdog
    if let Some(watchdog_timeout_period) = sd_notify::watchdog_enabled() {
        tokio::spawn(watchdog(watchdog_timeout_period / 2));
    }

    // Start the client
    info!("Starting Discord client");
    client
        .start()
        .await
        .expect("Unable to start serenity client");
}

async fn watchdog(send_period: std::time::Duration) {
    info!(
        "Spawning watchdog with send interval {}us",
        send_period.as_micros()
    );
    let mut interval = tokio::time::interval(send_period);
    // If we miss a tick then fire immediately and restart the interval from there
    // The other options are burst, where we'd send multiple unncessary messages
    // and skip where we'd wait for the next interval and possibly timeout in
    // the process.
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        interval.tick().await;
        // Failures will be handled by systemd watchdog timeout
        let _ = sd_notify::notify(&[NotifyState::Watchdog]);
    }
}
