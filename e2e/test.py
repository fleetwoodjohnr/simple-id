"""Desktop workflow in a temporary profile, offline (see run.sh): a phone search still works."""
import os
from wd import Session

s = Session(os.environ["APP"], os.environ["HOME"])


def click(label):
    s.click(f'//button[normalize-space(.)="{label}" or @aria-label="{label}"]', 15)


def write(name, value):
    s.type_into(f'//*[@name="{name}"]', value)


def see(text):
    s.wait(f'//*[contains(normalize-space(.),"{text}")]', 20)


try:
    s.wait('//input[@name="confirm"]', 20)
    s.shot("1-welcome")
    write("password", "Synthetic-Testing-Only")
    write("confirm", "Synthetic-Testing-Only")
    click("Create workspace")
    see("Save your recovery key")
    click("I saved my key")

    s.wait('//input[@name="first"]', 15)
    s.shot("2-search")
    write("phone", "202-456-1111")
    s.click('//button[@type="submit"]', 15)
    see("(202) 456-1111")
    s.shot("3-summary")

    click("Add finding")
    s.click('//select[@name="category"]/option[@value="people"]', 15)
    write("title", "Synthetic Relative")
    write("relation", "Sister")
    write("address", "1 Example Road, Austin, TX")
    s.click('//form//button[@type="submit"]', 15)
    see("Synthetic Relative (Sister)")
    s.click('//button[@role="tab"][contains(.,"Relatives")]', 15)
    s.wait('//button[contains(.,"Search this person")]', 15)
    s.shot("4-relatives")
    s.click('//button[@role="tab"][contains(.,"Search Links")]', 15)
    see("TruePeopleSearch (phone)")
    s.shot("5-links")
    # Adding a finding saved the report without being asked.
    see("Saved. Changes are kept automatically.")

    click("Reports")
    see("202-456-1111")
    s.shot("6-reports")
    click("Data Sources")
    see("HHS exclusions")
    see("EnformionGO")
    s.shot("7-sources")
    click("Settings")
    see("Version 0.3.0")
    see("Tavily key")
    click("Dark")
    s.shot("8-settings-dark")

    click("Lock")
    write("password", "Synthetic-Testing-Only")
    click("Unlock")
    click("Reports")
    s.click('//button[contains(.,"202-456-1111")]', 15)
    see("Synthetic Relative (Sister)")
    s.shot("9-reopened-dark")
    print("Desktop workflow passed")
finally:
    s.close()
