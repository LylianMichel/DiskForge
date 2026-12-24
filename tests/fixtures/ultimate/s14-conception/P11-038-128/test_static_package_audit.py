import unittest
from static_package_audit import config_check
class ConfigTests(unittest.TestCase):
 def test_synthetic_configs_pass_only_without_registration(self):
  main={"identifier":"com.diskforge.app","productName":"DiskForge"};installer={"bundle":{"targets":["nsis"],"windows":{"nsis":{"installMode":"currentUser"}}}};cap={"permissions":[]};manifest={"dependencies":{}};workflow="x86_64-pc-windows-msvc aarch64-pc-windows-msvc --config src-tauri/tauri-installer.conf.json --bundles nsis"
  self.assertTrue(all(config_check(main,installer,cap,manifest,workflow,[]).values()))
  self.assertFalse(config_check({**main,"bundle":{"fileAssociations":[{}]}},installer,cap,manifest,workflow,[])["no_visible_association_or_custom_hook_keys"])
  self.assertFalse(config_check(main,installer,cap,manifest,workflow,["fixture/unsafe.nsi"])["no_custom_nsis_scripts_tracked"])
  self.assertFalse(config_check(main,installer,{"permissions":["shell:allow-open"]},manifest,workflow,[])["no_capability_permissions"])
  self.assertFalse(config_check(main,installer,cap,{"dependencies":{"tauri-plugin-shell":"fixture"}},workflow,[])["no_shell_opener_fs_plugin_declared"])
