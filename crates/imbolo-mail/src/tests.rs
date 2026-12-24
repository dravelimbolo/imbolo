use std::path::PathBuf;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

use super::*;

fn settings(is_development: bool) -> Settings {
    Settings {
        url: None,
        from: None,
        public_url: None,
        address: None,
        data: PathBuf::new(),
        is_development,
    }
}

fn message() -> Message {
    Message {
        to: "ada@exemple.test".to_owned(),
        subject: "Bienvenue".to_owned(),
        text: "Bonjour Ada".to_owned(),
    }
}

/// Serveur minimal : accepte un message et rend ce qu'il a reçu.
async fn receive(listener: TcpListener) -> String {
    let (stream, _) = listener.accept().await.unwrap();
    let mut stream = BufReader::new(stream);
    stream.write_all(b"220 essai\r\n").await.unwrap();
    let mut received = String::new();
    let mut is_content = false;
    loop {
        let mut line = String::new();
        if stream.read_line(&mut line).await.unwrap() == 0 {
            return received;
        }
        received += &line;
        let answer: &[u8] = match line.trim_end() {
            "." => {
                stream.write_all(b"250 ok\r\n").await.unwrap();
                return received;
            }
            _ if is_content => continue,
            "DATA" => {
                is_content = true;
                b"354 ok\r\n"
            }
            _ => b"250 ok\r\n",
        };
        stream.write_all(answer).await.unwrap();
    }
}

#[tokio::test]
async fn envoie_a_un_serveur() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(receive(listener));
    let mailer = Mailer::new(Settings {
        url: Some(format!("smtp://{address}")),
        from: Some("Boutique <bonjour@exemple.test>".to_owned()),
        ..settings(true)
    })
    .unwrap();
    mailer.send(&message()).await.unwrap();
    let received = server.await.unwrap();
    for expected in [
        "MAIL FROM:<bonjour@exemple.test>",
        "RCPT TO:<ada@exemple.test>",
        "Subject: Bienvenue",
        "Bonjour Ada",
    ] {
        assert!(received.contains(expected), "{expected} : {received}");
    }
}

#[tokio::test]
async fn ecrit_les_messages_en_developpement() {
    let directory = tempfile::tempdir().unwrap();
    let mailer = Mailer::new(Settings {
        data: directory.path().to_owned(),
        ..settings(true)
    })
    .unwrap();
    assert_eq!(mailer.link("/a"), "http://127.0.0.1:3000/a");
    mailer.send(&message()).await.unwrap();
    let mut files = std::fs::read_dir(directory.path().join(DIRECTORY)).unwrap();
    let text = std::fs::read_to_string(files.next().unwrap().unwrap().path()).unwrap();
    assert_eq!(
        text,
        "À : ada@exemple.test\nObjet : Bienvenue\n\nBonjour Ada\n"
    );
}

#[tokio::test]
async fn refuse_une_adresse_qui_ajoute_un_destinataire() {
    let mailer = Mailer::new(settings(true)).unwrap();
    for to in [
        "ada@exemple.test\r\nBcc: eve@exemple.test",
        "ada@exemple.test, eve@exemple.test",
    ] {
        let to = to.to_owned();
        let error = mailer.send(&Message { to, ..message() }).await.unwrap_err();
        assert_eq!(error.kind, ErrorKind::Invalid);
    }
}

#[tokio::test]
async fn exige_un_serveur_chiffre_en_production() {
    let refusal = |url: Option<&str>| {
        let settings = Settings {
            url: url.map(ToOwned::to_owned),
            from: Some("bonjour@exemple.fr".to_owned()),
            public_url: Some("https://exemple.fr/".to_owned()),
            ..settings(false)
        };
        Mailer::new(settings).err()
    };
    for url in [
        None,
        Some("smtp://nom:secret@exemple.fr"),
        Some("smtp://nom:secret@exemple.fr?tls=opportunistic"),
    ] {
        let message = refusal(url).unwrap();
        assert!(
            message.contains(URL_VARIABLE) && !message.contains("secret"),
            "{message}"
        );
    }
    assert_eq!(refusal(Some("smtps://nom:secret@exemple.fr")), None);
    assert_eq!(
        refusal(Some("smtp://nom:secret@exemple.fr:587?tls=required")),
        None
    );
}

#[test]
fn exige_une_adresse_publique_en_production() {
    let refusal = |public_url: Option<&str>| {
        let public_url = public_url.map(ToOwned::to_owned);
        let settings = Settings {
            public_url,
            ..settings(false)
        };
        settings.public_url().unwrap_err()
    };
    assert!(refusal(None).contains(PUBLIC_URL_VARIABLE));
    assert!(refusal(Some("http://exemple.fr")).contains("https"));
}
