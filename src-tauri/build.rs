use std::fs;
use std::path::PathBuf;

fn main() {
  tauri_build::build();
  
  println!("cargo:rerun-if-changed=../dist");
  
  let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
  let target_dir = manifest_dir.join("target").join("x86_64-pc-windows-msvc").join("release");
  let resources_dir = target_dir.join("resources");
  
  let source_dist = PathBuf::from("../dist");
  
  if source_dist.exists() {
    let dist_target_dir = target_dir.join("dist");
    println!("Copying dist directory to: {:?}", dist_target_dir);
    if let Err(e) = copy_dir_recursive(&source_dist, &dist_target_dir) {
      eprintln!("Failed to copy dist directory to target_dir: {}", e);
    } else {
      println!("Successfully copied dist directory to target_dir");
    }
    
    let dist_resources_dir = resources_dir.join("dist");
    println!("Copying dist directory to: {:?}", dist_resources_dir);
    if let Err(e) = copy_dir_recursive(&source_dist, &dist_resources_dir) {
      eprintln!("Failed to copy dist directory to resources_dir: {}", e);
    } else {
      println!("Successfully copied dist directory to resources_dir");
    }
  } else {
    eprintln!("Source dist directory not found: {:?}", source_dist);
  }
}

fn copy_dir_recursive(source: &PathBuf, destination: &PathBuf) -> std::io::Result<()> {
  if !destination.exists() {
    fs::create_dir_all(destination)?;
  }
  
  for entry in fs::read_dir(source)? {
    let entry = entry?;
    let file_type = entry.file_type()?;
    let source_path = entry.path();
    let dest_path = destination.join(entry.file_name());
    
    if file_type.is_dir() {
      copy_dir_recursive(&source_path, &dest_path)?;
    } else {
      fs::copy(&source_path, &dest_path)?;
    }
  }
  
  Ok(())
}
