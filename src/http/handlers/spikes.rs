use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

pub async fn show(Params(spike): Params<String>) -> laravel::Result<Page> {
    let component = match spike.as_str() {
        "agents" => "Spikes/Agents",
        "replay" => "Spikes/Replay",
        _ => laravel::abort!(404),
    };

    Ok(inertia::render(component, props! {}))
}
