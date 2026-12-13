// Source: core/src/mindustry/type/Weather.java
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
use crate::{
    arc::math::Vec2,
    core::World,
    ctype::ContentRef,
    entities::weather_entities::WeatherEntities,
    net::{Net, rpc::RpcPacket, rpc_schema::RpcId},
};

pub fn create_weather_body(
    world: &mut World,
    weather: ContentRef,
    intensity: f32,
    duration: f32,
    wind_x: f32,
    wind_y: f32,
) {
    WeatherEntities::create_weather(
        world, weather, intensity, duration, Vec2::new(wind_x, wind_y),
    );
}

pub fn create_weather(
    net: &mut Net,
    world: &mut World,
    weather: ContentRef,
    intensity: f32,
    duration: f32,
    wind_x: f32,
    wind_y: f32,
) -> std::io::Result<()> {
    let local_weather = weather.clone();
    net.generated_call(
        RpcId::CreateWeather,
        || {
            create_weather_body(world, local_weather, intensity, duration, wind_x, wind_y);
            Ok(())
        },
        || RpcPacket::new(RpcId::CreateWeather, |out| {
            out.write_i16(weather.id())?;
            out.write_f32(intensity)?;
            out.write_f32(duration)?;
            out.write_f32(wind_x)?;
            out.write_f32(wind_y)
        }),
    )
}
