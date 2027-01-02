//! What a host does so that friends can come in: it draws the numbers nobody
//! can guess, and knows the link that leads to its session.

use ow_port_net::ServerAddress;
use ow_runtime::{HouseInvitation, INVITATION_GAP, SECRETS_KEPT, Secrets, Simulation};
use ow_session::invitation_of;

/// Draws a number nobody can guess, or none where the system has none to give.
pub type DrawSecret = fn() -> Option<u128>;

/// Sees to it that the server half of `simulation` has numbers for the invitations
/// of its players. To be called every frame; it draws only what was used up.
pub fn keep_secrets(simulation: &mut Simulation, draw: DrawSecret) {
    let Some(server) = simulation.server_mut() else {
        return;
    };
    let world = server.world_mut();
    if world.resource::<Secrets>().is_none() {
        world.insert_resource(Secrets::default());
    }
    if let Some(secrets) = world.resource_mut::<Secrets>() {
        while secrets.0.len() < SECRETS_KEPT {
            let Some(secret) = draw() else {
                return;
            };
            secrets.0.push(secret);
        }
    }
}

/// Gives the session of `simulation` an invitation of its own, in place of the one
/// it had: everyone who comes with it is in one group. Returns it.
pub fn invite_friends(simulation: &mut Simulation, draw: DrawSecret) -> Result<String, String> {
    let secret = draw().ok_or("this system gives no random numbers to make an invitation of")?;
    let invitation = invitation_of(secret);
    set_invitation(simulation, &invitation)?;
    Ok(invitation)
}

/// Gives a session the invitation it had before, so that the links to it stay good.
pub fn set_invitation(simulation: &mut Simulation, invitation: &str) -> Result<(), String> {
    let server = simulation
        .server_mut()
        .ok_or("the session is on another machine")?;
    let world = server.world_mut();
    world.insert_resource(HouseInvitation(invitation.to_owned()));
    Ok(())
}

/// The link to the server at `address` with a gap where an invitation goes. What
/// cannot be read as an address gives an empty one.
pub fn way_in(address: &str) -> String {
    ServerAddress::parse(address)
        .map(|server| {
            ServerAddress {
                invitation: Some(INVITATION_GAP.to_owned()),
                ..server
            }
            .to_string()
        })
        .unwrap_or_default()
}

/// A link with its gap filled.
pub fn with_invitation(way_in: &str, invitation: &str) -> String {
    way_in.replace(INVITATION_GAP, invitation)
}

/// The address a connection is made to: the one given without the invitation in
/// it, which is for the server to read and not for the way there, and the server's
/// where a page's was given.
pub fn address_of(link: &str) -> String {
    match ServerAddress::parse(link) {
        Ok(server) if link.contains('?') => ServerAddress {
            invitation: None,
            ..server
        }
        .to_string(),
        _ => link.to_owned(),
    }
}

/// Has the client half of `simulation` come with the invitation in `link`, if there is
/// one, and tells it the way in that friends of its player need, as [`way_in`] gives it.
pub fn come_by(simulation: &mut Simulation, link: &str, way_in: &str) {
    let invitation = ServerAddress::parse(link)
        .ok()
        .and_then(|server| server.invitation)
        .unwrap_or_default();
    if let Some(client) = simulation.client_mut() {
        client.set_invitation(&invitation);
        client.set_way_in(way_in);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_leads_to_the_server_and_carries_the_invitation() {
        let hash = "ab".repeat(32);
        let address = format!("https://192.0.2.7:7777/#sha256={hash}");
        let way = way_in(&address);
        let link = with_invitation(&way, "abcdefghjkmnpqrs");
        assert_eq!(
            link,
            format!("https://192.0.2.7:7777/?invitation=abcdefghjkmnpqrs#sha256={hash}")
        );
        assert_eq!(address_of(&link), address);
        // A link made from a link has the gap again.
        assert_eq!(way_in(&link), way);
        assert_eq!(address_of("ws://a:1/some/path"), "ws://a:1/some/path");
        assert_eq!(
            address_of("https://play.example/?connect=ws%3A%2F%2Fa%3A1&invitation=x"),
            "ws://a:1"
        );
        assert_eq!(address_of("udp://a:1/?invitation=x"), "udp://a:1");
    }

    #[test]
    fn a_server_is_kept_in_numbers() {
        let mut simulation = crate::dedicated_test_scene();
        keep_secrets(&mut simulation, || None);
        keep_secrets(&mut simulation, || Some(7));
        let kept = |simulation: &Simulation| {
            let world = simulation.server().unwrap().world();
            world.resource::<Secrets>().unwrap().0.len()
        };
        assert_eq!(kept(&simulation), SECRETS_KEPT);
        let invitation = invite_friends(&mut simulation, || Some(7)).unwrap();
        assert_eq!(invitation, invitation_of(7));
        assert!(invite_friends(&mut simulation, || None).is_err());
    }
}
