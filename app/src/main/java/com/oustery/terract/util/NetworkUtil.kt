package com.oustery.terract.util

import java.net.Inet4Address
import java.net.InetAddress
import java.net.NetworkInterface

/** Helpers for discovering the device's IPv4 addresses on the LAN. */
object NetworkUtil {

    /** All usable IPv4 addresses, site-local (private) ones first. */
    fun allIpv4(): List<String> {
        val out = mutableListOf<String>()
        val interfaces = try {
            NetworkInterface.getNetworkInterfaces()?.toList().orEmpty()
        } catch (e: Exception) {
            return out
        }
        for (iface in interfaces) {
            val up = try {
                iface.isUp
            } catch (e: Exception) {
                false
            }
            val loopback = try {
                iface.isLoopback
            } catch (e: Exception) {
                true
            }
            if (!up || loopback) continue
            for (addr in iface.inetAddresses) {
                if (addr is Inet4Address && !addr.isLoopbackAddress) {
                    val host = addr.hostAddress ?: continue
                    if (host !in out) out.add(host)
                }
            }
        }
        out.sortByDescending { ip ->
            runCatching { InetAddress.getByName(ip).isSiteLocalAddress }.getOrDefault(false)
        }
        return out
    }

    /** Primary LAN IPv4 address, or null when the device has none. */
    fun primaryIpv4(): String? = allIpv4().firstOrNull()
}
