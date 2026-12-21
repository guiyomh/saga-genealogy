//! Port of gramps/gen/lib/placetype.py

use crate::gramps_type;

gramps_type! {
    /// Gramps `PlaceType`: class encapsulating the type of a place.
    pub enum PlaceType: "PlaceType" {
        Unknown = UNKNOWN = -1,
        Country = COUNTRY = 1,
        State = STATE = 2,
        County = COUNTY = 3,
        City = CITY = 4,
        Parish = PARISH = 5,
        Locality = LOCALITY = 6,
        Street = STREET = 7,
        Province = PROVINCE = 8,
        Region = REGION = 9,
        Department = DEPARTMENT = 10,
        Neighborhood = NEIGHBORHOOD = 11,
        District = DISTRICT = 12,
        Borough = BOROUGH = 13,
        Municipality = MUNICIPALITY = 14,
        Town = TOWN = 15,
        Village = VILLAGE = 16,
        Hamlet = HAMLET = 17,
        Farm = FARM = 18,
        Building = BUILDING = 19,
        Number = NUMBER = 20,
    }
    custom: CUSTOM = 0;
    default: UNKNOWN;
    datamap: [
        (UNKNOWN, "Unknown", "Unknown"),
        (CUSTOM, "Custom", "Custom"),
        (COUNTRY, "Country", "Country"),
        (STATE, "State", "State"),
        (COUNTY, "County", "County"),
        (CITY, "City", "City"),
        (PARISH, "Parish", "Parish"),
        (LOCALITY, "Locality", "Locality"),
        (STREET, "Street", "Street"),
        (PROVINCE, "Province", "Province"),
        (REGION, "Region", "Region"),
        (DEPARTMENT, "Department", "Department"),
        (NEIGHBORHOOD, "Neighborhood", "Neighborhood"),
        (DISTRICT, "District", "District"),
        (BOROUGH, "Borough", "Borough"),
        (MUNICIPALITY, "Municipality", "Municipality"),
        (TOWN, "Town", "Town"),
        (VILLAGE, "Village", "Village"),
        (HAMLET, "Hamlet", "Hamlet"),
        (FARM, "Farm", "Farm"),
        (BUILDING, "Building", "Building"),
        (NUMBER, "Number", "Number"),
    ];
}
