import type { Contact, CustomField, Segment, Tag } from "../types/contacts";
import { DAY, HOUR, ago, hash } from "../utils/time";

/** The demo business starts with no tags, like every new business; untagged contacts show as "Default". */
export const seedTags: Tag[] = [];

export const seedCustomFields: CustomField[] = [
  { id: "f1", key: "city", label: "City", type: "text" },
  { id: "f2", key: "customer_type", label: "Customer type", type: "text" },
  { id: "f3", key: "reference_number", label: "Reference number", type: "text" },
];

const names = [
  "Aarav Sharma", "Ananya Iyer", "Rohan Gupta", "Kavya Nair", "Vikram Singh", "Isha Patel",
  "Arjun Reddy", "Meera Joshi", "Karan Malhotra", "Diya Kapoor", "Aditya Rao", "Sneha Kulkarni",
  "Rahul Verma", "Pooja Desai", "Nikhil Menon", "Riya Chatterjee", "Siddharth Bose", "Neha Agarwal",
  "Manish Pandey", "Tanvi Shah", "Harsh Vardhan", "Priyanka Das", "Varun Khanna", "Aisha Khan",
  "Yash Thakur", "Shreya Ghosh", "Kunal Bhatt", "Nisha Pillai", "Gaurav Saxena", "Lakshmi Rao",
  "Omkar Patil", "Fatima Sheikh", "Dev Arora", "Simran Kaur", "Akash Mishra", "Pallavi Jain",
  "Ritesh Yadav", "Anjali Mehta", "Sameer Qureshi", "Divya Krishnan", "Tarun Bajaj", "Zoya Mirza",
];
const cities = ["Mumbai", "Pune", "Delhi", "Bengaluru", "Chennai", "Hyderabad", "Kolkata", "Ahmedabad"];
const sources = ["Website form", "Walk-in", "Facebook lead ad", "CSV import", "WhatsApp click-to-chat"];

export const seedContacts: Contact[] = names.map((name, i) => {
  const h = hash(name);
  const created = ago((i * 2.7 + 1) * DAY + (h % 20) * HOUR);
  const consent = i % 11 === 4 ? "opted_out" : i % 13 === 7 ? "unknown" : "opted_in";
  const tagIds: string[] = [];
  const first = name.split(" ")[0].toLowerCase();
  return {
    id: `c${i + 1}`,
    name,
    phone: `+9198${String(10000000 + (h % 89999999)).padStart(8, "0")}`,
    email: i % 6 === 5 ? null : `${first}${i}@example.com`,
    tagIds,
    fields: {
      city: cities[(h >> 3) % cities.length],
      customer_type: i % 4 === 1 ? "Wholesale" : i % 3 === 0 ? "Returning" : "New",
      ...(i % 2 === 0 ? { reference_number: `REF-${1000 + i * 7}` } : {}),
    },
    consent,
    consentSource: consent === "unknown" ? null : sources[h % sources.length],
    consentAt: consent === "unknown" ? null : created,
    optedOutAt: consent === "opted_out" ? ago((h % 10) * DAY + HOUR) : null,
    createdAt: created,
    updatedAt: created,
    lastMessageAt: i < 10 ? ago((i + 1) * 5 * HOUR) : null,
  };
});

export const seedSegments: Segment[] = [
  {
    id: "s1",
    name: "Returning customers",
    description: "Returning customers who have opted in.",
    groups: [
      [
        { attribute: "field.customer_type", operator: "equals", value: "Returning" },
        { attribute: "consent", operator: "equals", value: "opted_in" },
      ],
    ],
    createdAt: ago(60 * DAY),
  },
  {
    id: "s2",
    name: "Wholesale buyers",
    description: "Contacts whose customer type is Wholesale.",
    groups: [[{ attribute: "field.customer_type", operator: "equals", value: "Wholesale" }]],
    createdAt: ago(20 * DAY),
  },
];
