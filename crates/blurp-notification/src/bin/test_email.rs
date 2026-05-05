use blurp_notification::{EmailService, MailgunProvider, SmtpProvider};
use blurp_notification::models::*;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    dotenvy::from_filename(".env.local").ok();
    
    let args: Vec<String> = std::env::args().collect();
    let provider_type = args.get(1).map(|s| s.as_str()).unwrap_or("mailgun");
    let to_email = args.get(2).map(|s| s.as_str()).unwrap_or("test@infomedialink.com");
    
    println!("Testing {} provider, sending to {}", provider_type, to_email);
    
    let svc: EmailService = match provider_type {
        "smtp" => {
            let provider = SmtpProvider::from_env().expect("SMTP config");
            EmailService::new(Box::new(provider))
        }
        _ => {
            let provider = MailgunProvider::from_env().expect("Mailgun config");
            EmailService::new(Box::new(provider))
        }
    };
    
    // Test magic link email
    let result = svc.send_magic_link(
        to_email,
        MagicLinkData {
            name: "Test User".into(),
            magic_link: "https://sorastore.com/auth/magic?token=abc123xyz".into(),
            expires_in_minutes: 15,
        }
    ).await;
    
    match result {
        Ok(_) => println!("✓ Email sent successfully!"),
        Err(e) => println!("✗ Error: {:?}", e),
    }
}
