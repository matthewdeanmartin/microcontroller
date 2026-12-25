//! Games: their routes.
use super::*;

impl App {
    /// `/api/v1/games/{id}[/interest]`
    pub(super) fn game_route(
        &self,
        method: &str,
        rest: &str,
        req: &Request<'_>,
        reply: &mut Reply<'_>,
        _now: u64,
    ) -> Result<(), ApiError> {
        let parts: Vec<&str> = rest.split('/').collect();
        let id = parse_id(parts[0], "No such game")?;
        let c = self.caller(req)?;
        match (method, &parts[1..]) {
            ("GET", []) => {
                let inner = self.lock();
                let game = inner
                    .state
                    .game(id)
                    .ok_or_else(|| ApiError::not_found("No such game"))?;
                reply.wire(req, &views::game_detail(&inner.state, game, c.id));
            }
            ("PATCH", []) => {
                let input: GameInput = req.decode()?;
                let view = self.mutate(|inner| {
                    inner.state.edit_game(c.id, id, &input)?;
                    Ok(views::game(
                        &inner.state,
                        inner.state.game(id).expect("edited"),
                        c.id,
                    ))
                })?;
                reply.wire(req, &view);
            }
            ("PUT" | "DELETE", ["interest"]) => {
                let view = self.mutate(|inner| {
                    inner.state.set_interest(c.id, id, method == "PUT")?;
                    Ok(views::game(
                        &inner.state,
                        inner.state.game(id).expect("exists"),
                        c.id,
                    ))
                })?;
                reply.wire(req, &view);
            }
            _ => return Err(no_route()),
        }
        Ok(())
    }
}
