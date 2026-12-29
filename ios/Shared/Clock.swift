import Foundation

/// yyyyMMddHHmmss, the time of a swiped text's variables.
func clockNow(_ date: Date = Date(), _ zone: TimeZone = .current) -> Int64 {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = zone
    let c = calendar.dateComponents([.year, .month, .day, .hour, .minute, .second], from: date)
    return [c.month, c.day, c.hour, c.minute, c.second].reduce(Int64(c.year ?? 0)) { $0 * 100 + Int64($1 ?? 0) }
}
