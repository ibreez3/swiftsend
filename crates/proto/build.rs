fn main() -> Result<(), Box<dyn std::error::Error>> {
    let proto_dir = "proto";

    tonic_build::configure()
        .build_server(true)
        .build_client(true)
        .compile_protos(
            &[format!("{}/signaling.proto", proto_dir)],
            &[proto_dir.to_string()],
        )?;

    tonic_build::configure()
        .build_server(false)
        .build_client(false)
        .compile_protos(
            &[format!("{}/transfer.proto", proto_dir)],
            &[proto_dir.to_string()],
        )?;

    Ok(())
}
