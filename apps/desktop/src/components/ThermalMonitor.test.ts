import { describe, expect, it } from "vitest";
import { thermalPeak, validSensors } from "./ThermalMonitor";
import { isInstalledMsi } from "./JobArtifactActions";
describe("thermal readings",()=>{
  it("uses only valid actual readings and returns the hottest sensor",()=>{
    const sensor={kind:"CPU",name:"Package",source:"test"};
    const values=validSensors([{...sensor,celsius:67},{...sensor,celsius:82},{...sensor,celsius:0},{...sensor,celsius:NaN},{...sensor,celsius:190},{...sensor,celsius:"90"},null]);
    expect(values).toHaveLength(2); expect(thermalPeak(values,"CPU")).toBe(82); expect(thermalPeak(values,"GPU")).toBeNull();
  });
  it("never substitutes zero for unavailable data",()=>{expect(validSensors(null)).toEqual([]);expect(thermalPeak([],"SSD / drive")).toBeNull();});
});
describe("installed package visibility",()=>{
  const artifact={run_id:"1",attempt:"1",name:"Buildverra",bytes:1,path:"C:/archive/Buildverra_0.0.16_x64_en-US.msi"};
  it("hides only an exact installed version",()=>{
    expect(isInstalledMsi(artifact,"0.0.16")).toBe(true);
    expect(isInstalledMsi(artifact,"0.0.14")).toBe(false);
    expect(isInstalledMsi(artifact,null)).toBe(false);
  });
});
